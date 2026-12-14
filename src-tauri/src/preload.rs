//! Precarga: deja guardado de una vez lo que enseña la biblioteca (logros, amigos, iconos, portadas,
//! fondos y logos) para que nada se vaya pidiendo al abrir cada ficha. Solo pide lo que falta, así que
//! con todo al día no sale ninguna petición.

use crate::commands::AppState;
use crate::db::{self, library as lib};
use crate::{cmd_media, hub, imgcache, secrets, steam, vdf};
use rusqlite::{Connection, params};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

type Res<T> = Result<T, String>;

const DONE_KEY: &str = "preload_done";
const WORKERS: usize = 8;
/// Separación entre peticiones de imágenes: son archivos estáticos de la red de distribución de Steam.
const IMG_GAP: Duration = Duration::from_millis(20);
/// Tras este número de fallos seguidos se entiende que no hay conexión y se deja para otro momento.
const MAX_FAILS: usize = 5;

static RUNNING: AtomicBool = AtomicBool::new(false);

struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub achievements: usize,
    pub images: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

fn conn(s: &State<'_, AppState>) -> Res<Connection> {
    let c = Connection::open(&s.paths.db).map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
    Ok(c)
}

fn progress(app: &AppHandle, phase: &str, done: usize, total: usize) {
    let _ = app.emit("sync-progress", serde_json::json!({ "task": "preload", "phase": phase, "done": done, "total": total }));
}

fn game_ids(c: &Connection) -> Res<Vec<String>> {
    let mut st = c.prepare("SELECT id FROM games").map_err(|e| e.to_string())?;
    let ids = st.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    Ok(ids)
}

/// Juegos cuyos logros faltan, o que se han jugado desde la última vez que se miraron.
pub fn pending_achievements(c: &Connection) -> Res<Vec<(String, u32)>> {
    let mut out = vec![];
    for id in game_ids(c)? {
        let Some(appid) = steam::appid_of(c, &id) else { continue };
        let stale: bool = c
            .query_row(
                "SELECT NOT EXISTS (SELECT 1 FROM ach_meta m WHERE m.game_id=?1)
                     OR EXISTS (SELECT 1 FROM ach_meta m JOIN sources s ON s.game_id=m.game_id WHERE m.game_id=?1 AND s.last_played > m.fetched_at)",
                [&id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if stale {
            out.push((id, appid));
        }
    }
    Ok(out)
}

/// Imagen pendiente: se prueban las direcciones en orden hasta que una funcione.
struct Job {
    urls: Vec<String>,
    kind: &'static str,
}

fn image_jobs(c: &Connection, dir: &std::path::Path, steam_root: Option<&std::path::Path>) -> Res<Vec<Job>> {
    // Lo que no existe en ningún sitio no se vuelve a pedir en 30 días.
    let failed: HashSet<String> = {
        let mut st = c.prepare("SELECT key, fetched_at FROM hub_cache WHERE key LIKE 'noimg/%'").map_err(|e| e.to_string())?;
        st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .filter(|(_, at)| steam::is_fresh(at, 24 * 30))
            .map(|(k, _)| k)
            .collect()
    };
    let mut jobs = vec![];
    let mut add = |urls: Vec<String>, kind: &'static str| {
        let Some(first) = urls.first() else { return };
        if failed.contains(&fail_key(first, kind)) || urls.iter().any(|u| imgcache::cached(c, dir, u, kind).is_some()) {
            return;
        }
        jobs.push(Job { urls, kind });
    };
    for id in game_ids(c)? {
        for kind in ["icon", "cover", "banner", "logo"] {
            add(imgcache::candidates(c, &id, kind, steam_root), kind);
        }
    }
    let mut st = c
        .prepare("SELECT icon FROM achievements WHERE icon LIKE 'https://%' UNION SELECT icon_gray FROM achievements WHERE icon_gray LIKE 'https://%'")
        .map_err(|e| e.to_string())?;
    for url in st.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.filter_map(Result::ok) {
        add(vec![url], "icon");
    }
    Ok(jobs)
}

fn fail_key(url: &str, kind: &str) -> String {
    format!("noimg/{kind}/{url}")
}

/// `true` mientras no se haya completado nunca: la app enseña entonces la pantalla de carga.
#[tauri::command(async)]
pub fn preload_status(s: State<'_, AppState>) -> Res<bool> {
    let c = conn(&s)?;
    let has_account = secrets::has(secrets::STEAM_KEY) && db::get_setting(&c, "steamId").is_some();
    Ok(db::get_setting(&c, DONE_KEY).is_none() && (has_account || !game_ids(&c)?.is_empty()))
}

/// Sincroniza si toca y precarga lo que falte. `None` si ya había una precarga en marcha.
#[tauri::command(async)]
pub fn preload(app: AppHandle, s: State<'_, AppState>) -> Res<Option<Report>> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    let _guard = Running;
    let mut rep = Report::default();
    // La pantalla de carga es solo de la primera vez, aunque algo falle o se cierre a medias: lo que
    // falte se completa en segundo plano en los siguientes arranques.
    db::set_setting(&conn(&s)?, DONE_KEY, "1")?;

    progress(&app, "library", 0, 1);
    match cmd_media::run_sync(&app, &s, false) {
        Ok(r) => rep.errors.extend(r.errors),
        Err(e) => rep.errors.push(e),
    }

    let mut c = conn(&s)?;
    let key = secrets::get(secrets::STEAM_KEY);
    let creds = key.clone().zip(db::get_setting(&c, "steamId"));
    let clean = |m: String| match &key {
        Some(k) => secrets::scrub(&m, &[k]),
        None => m,
    };

    // Logros: lista completa de cada juego y cuáles están desbloqueados.
    let pending = pending_achievements(&c)?;
    let mut fails = 0;
    for (i, (id, appid)) in pending.iter().enumerate() {
        progress(&app, "achievements", i, pending.len());
        match steam::refresh_achievements(&s.net, &mut c, creds.as_ref().map(|(k, i)| (k.as_str(), i.as_str())), id, *appid, "spanish") {
            Ok(()) => {
                rep.achievements += 1;
                fails = 0;
            }
            Err(e) => {
                rep.failed += 1;
                fails += 1;
                if fails >= MAX_FAILS {
                    rep.errors.push(clean(e));
                    break;
                }
            }
        }
    }

    // Amigos: una sola pasada deja sus bibliotecas guardadas y sirve para todos los juegos.
    if let Some((k, sid)) = &creds
        && let Some(appid) = game_ids(&c)?.iter().find_map(|id| steam::appid_of(&c, id))
    {
        progress(&app, "friends", 0, 1);
        if let Err(e) = hub::friends(&s.net, &c, k, sid, appid) {
            rep.errors.push(clean(e));
        }
        let _ = hub::profile(&s.net, &c, k, sid);
    }

    // Imágenes: varias a la vez; la base de datos solo la escribe este hilo.
    let dir = cmd_media::cache_dir(&s);
    let jobs = image_jobs(&c, &dir, vdf::steam_root().as_deref())?;
    let total = jobs.len();
    progress(&app, "images", 0, total);
    let queue = Mutex::new(jobs.into_iter());
    let (tx, rx) = mpsc::channel();
    let net = &s.net;
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            let tx = tx.clone();
            let queue = &queue;
            scope.spawn(move || {
                // El candado solo se tiene mientras se saca el siguiente trabajo, no durante la descarga.
                let next = || queue.lock().ok().and_then(|mut q| q.next());
                while let Some(job) = next() {
                    let got = job.urls.iter().find_map(|u| imgcache::load(net, u, job.kind, IMG_GAP).ok().map(|w| (u.clone(), w)));
                    if tx.send((job, got)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for (n, (job, got)) in rx.iter().enumerate() {
            match got.and_then(|(url, webp)| imgcache::store(&c, &dir, &url, job.kind, &webp).ok()) {
                Some(_) => rep.images += 1,
                None => {
                    rep.failed += 1;
                    let _ = c.execute(
                        "INSERT INTO hub_cache(key,json,fetched_at) VALUES (?1,'null',?2) ON CONFLICT(key) DO UPDATE SET fetched_at=excluded.fetched_at",
                        params![fail_key(&job.urls[0], job.kind), lib::now_iso()],
                    );
                }
            }
            if n % 10 == 0 || n + 1 == total {
                progress(&app, "images", n + 1, total);
            }
        }
    });
    imgcache::enforce_budget(&c, &dir, imgcache::budget_bytes(&c))?;

    if let Ok(mut f) = s.failed_images.lock() {
        f.clear();
    }
    let _ = app.emit("sync-progress", serde_json::json!({ "task": "done", "done": 1, "total": 1 }));
    Ok(Some(rep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_quedan_pendientes_los_logros_que_faltan_o_de_juegos_recien_jugados() {
        let mut c = db::memory();
        let game = |appid| steam::Owned { appid, name: format!("J{appid}"), minutes: 1, last_played: Some("2026-01-02T00:00:00Z".into()), icon: None };
        steam::sync_library(&mut c, &[game(1), game(2), game(3)], &Default::default()).unwrap();
        c.execute("INSERT INTO ach_meta(game_id,fetched_at) VALUES ('steam-2','2026-01-03T00:00:00Z'), ('steam-3','2026-01-01T00:00:00Z')", []).unwrap();
        let mut ids: Vec<u32> = pending_achievements(&c).unwrap().into_iter().map(|(_, a)| a).collect();
        ids.sort();
        assert_eq!(ids, [1, 3]);
    }
}
