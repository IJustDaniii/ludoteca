//! Imágenes, SteamGridDB, IGDB, sincronización incremental y registro de red.
//! Las fuentes externas solo ofrecen opciones: nada se aplica sin que el usuario elija.

use crate::commands::AppState;
use crate::db::{self, library as lib};
use crate::{epic, imgcache, secrets, sgdb, steam};
use rusqlite::{Connection, params};
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

type Res<T> = Result<T, String>;

fn conn(s: &State<'_, AppState>) -> Res<Connection> {
    let c = Connection::open(&s.paths.db).map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
    Ok(c)
}

pub fn cache_dir(s: &AppState) -> std::path::PathBuf {
    s.paths.data.join("imgcache")
}

/// Ruta de la imagen de un juego (bajándola solo si hace falta y está permitido). `None` → se dibuja la portada generada.
#[tauri::command(async)]
pub fn image_get(s: State<'_, AppState>, id: String, kind: String) -> Res<Option<String>> {
    let key = format!("{id}/{kind}");
    // Si ya falló en esta sesión no se vuelve a intentar (evita repetir peticiones inútiles).
    if s.failed_images.lock().map(|f| f.contains(&key)).unwrap_or(false) {
        return Ok(None);
    }
    let c = conn(&s)?;
    let r = imgcache::image_for(&s.net, &c, &cache_dir(&s), &id, &kind)?;
    if r.is_none()
        && let Ok(mut f) = s.failed_images.lock()
    {
        f.insert(key);
    }
    Ok(r.map(|p| p.to_string_lossy().to_string()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub files: i64,
    pub bytes: i64,
    pub budget_mb: u64,
}

#[tauri::command(async)]
pub fn image_cache_stats(s: State<'_, AppState>) -> Res<CacheStats> {
    let c = conn(&s)?;
    let (files, bytes) = imgcache::stats(&c);
    Ok(CacheStats { files, bytes, budget_mb: imgcache::budget_bytes(&c) / (1024 * 1024) })
}

#[tauri::command(async)]
pub fn image_cache_clear(s: State<'_, AppState>) -> Res<()> {
    let c = conn(&s)?;
    imgcache::clear(&c, &cache_dir(&s))?;
    if let Ok(mut f) = s.failed_images.lock() {
        f.clear();
    }
    Ok(())
}

/// Aplica el presupuesto de caché (al cambiarlo en Ajustes).
#[tauri::command(async)]
pub fn image_cache_budget(s: State<'_, AppState>, mb: u64) -> Res<()> {
    let c = conn(&s)?;
    db::set_setting(&c, "cacheMb", &mb.clamp(50, 20_000).to_string())?;
    imgcache::enforce_budget(&c, &cache_dir(&s), imgcache::budget_bytes(&c))?;
    Ok(())
}

#[derive(Serialize)]
pub struct Prefetch {
    pub done: usize,
    pub total: usize,
    pub failed: usize,
}

/// Baja de una vez iconos, portadas, fondos y logos de los juegos con imagen remota (a petición del usuario).
/// Las ya guardadas no se piden otra vez; el presupuesto de la caché sigue mandando.
#[tauri::command(async)]
pub fn images_prefetch(app: AppHandle, s: State<'_, AppState>) -> Res<Prefetch> {
    let c = conn(&s)?;
    let mut st = c
        .prepare("SELECT game_id FROM sources WHERE platform='steam' UNION SELECT game_id FROM edits WHERE steam_appid IS NOT NULL UNION SELECT game_id FROM remote_images")
        .map_err(|e| e.to_string())?;
    let ids: Vec<String> = st.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    drop(st);
    let kinds = ["icon", "cover", "logo", "banner"];
    let total = ids.len() * kinds.len();
    let (mut done, mut failed) = (0usize, 0usize);
    for (i, id) in ids.iter().enumerate() {
        for k in kinds {
            match imgcache::image_for(&s.net, &c, &cache_dir(&s), id, k) {
                Ok(Some(_)) => done += 1,
                _ => failed += 1,
            }
        }
        if i % 5 == 0 {
            let _ = app.emit("sync-progress", serde_json::json!({ "task": "images", "done": (i + 1) * kinds.len(), "total": total }));
        }
    }
    let _ = app.emit("sync-progress", serde_json::json!({ "task": "done", "done": 1, "total": 1 }));
    if let Ok(mut f) = s.failed_images.lock() {
        f.clear();
    }
    Ok(Prefetch { done, total, failed })
}

// ----- claves de SteamGridDB e IGDB -----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaStatus {
    pub sgdb: bool,
    pub igdb: bool,
}

#[tauri::command(async)]
pub fn media_status() -> MediaStatus {
    MediaStatus { sgdb: secrets::has(secrets::SGDB_KEY), igdb: secrets::has(secrets::IGDB_ID) && secrets::has(secrets::IGDB_SECRET) }
}

fn clean_key(k: &str) -> Res<String> {
    let k = k.trim();
    if k.len() < 8 || k.len() > 128 || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("La clave no parece válida. Cópiala entera, sin espacios.".into());
    }
    Ok(k.to_string())
}

#[tauri::command(async)]
pub fn sgdb_set_key(key: String) -> Res<()> {
    secrets::set(secrets::SGDB_KEY, &clean_key(&key)?)
}

#[tauri::command(async)]
pub fn sgdb_clear_key() {
    secrets::delete(secrets::SGDB_KEY);
}

#[tauri::command(async)]
pub fn igdb_set(client_id: String, secret: String) -> Res<()> {
    let (i, k) = (clean_key(&client_id)?, clean_key(&secret)?);
    secrets::set(secrets::IGDB_ID, &i)?;
    secrets::set(secrets::IGDB_SECRET, &k)
}

#[tauri::command(async)]
pub fn igdb_clear() {
    secrets::delete(secrets::IGDB_ID);
    secrets::delete(secrets::IGDB_SECRET);
}

fn scrub(msg: String) -> String {
    let keys: Vec<String> = [secrets::SGDB_KEY, secrets::IGDB_ID, secrets::IGDB_SECRET, secrets::STEAM_KEY].iter().filter_map(|k| secrets::get(k)).collect();
    secrets::scrub(&msg, &keys.iter().map(String::as_str).collect::<Vec<_>>())
}

// ----- opciones de imagen -----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageOptions {
    /// Opciones de la tienda (rutas con hash y de reserva).
    pub store: Vec<String>,
    /// Opciones de SteamGridDB (vacías si no hay clave).
    pub grid: Vec<sgdb::Asset>,
    pub grid_name: Option<String>,
    pub current: Option<String>,
}

#[tauri::command(async)]
pub fn image_options(s: State<'_, AppState>, id: String, kind: String) -> Res<ImageOptions> {
    if !crate::images::kind_ok(&kind) {
        return Err("tipo de imagen desconocido".into());
    }
    let c = conn(&s)?;
    let store = imgcache::candidates(&c, &id, &kind);
    let title: String = c.query_row("SELECT COALESCE(e.title, g.title) FROM games g LEFT JOIN edits e ON e.game_id=g.id WHERE g.id=?1", [&id], |r| r.get(0)).map_err(|e| e.to_string())?;
    let current = c.query_row("SELECT url FROM remote_images WHERE game_id=?1 AND kind=?2 AND source='user'", params![id, kind], |r| r.get(0)).ok();
    let (mut grid, mut grid_name) = (vec![], None);
    if let Some(key) = secrets::get(secrets::SGDB_KEY) {
        let found = sgdb::find_game(&s.net, &key, steam::appid_of(&c, &id), &title).map_err(scrub)?;
        if let Some((gid, name)) = found {
            grid = sgdb::assets(&s.net, &key, gid, &kind).map_err(scrub)?;
            grid_name = Some(name);
        }
    }
    Ok(ImageOptions { store, grid, grid_name, current })
}

/// El usuario elige una imagen remota: se guarda su elección (la sincronización no la pisa) y se baja ya.
#[tauri::command(async)]
pub fn image_choose(s: State<'_, AppState>, id: String, kind: String, url: String) -> Res<()> {
    if !crate::images::kind_ok(&kind) || !imgcache::allowed_url(&url) {
        return Err("Imagen no permitida".into());
    }
    let c = conn(&s)?;
    imgcache::fetch_and_store(&s.net, &c, &cache_dir(&s), &url, &kind, imgcache::budget_bytes(&c))?;
    c.execute("INSERT INTO remote_images(game_id,kind,url,source) VALUES (?1,?2,?3,'user') ON CONFLICT(game_id,kind) DO UPDATE SET url=excluded.url, source='user'", params![id, kind, url]).map_err(|e| e.to_string())?;
    if let Ok(mut f) = s.failed_images.lock() {
        f.remove(&format!("{id}/{kind}"));
    }
    Ok(())
}

/// Vuelve a la imagen de la tienda.
#[tauri::command(async)]
pub fn image_unchoose(s: State<'_, AppState>, id: String, kind: String) -> Res<()> {
    let c = conn(&s)?;
    c.execute("DELETE FROM remote_images WHERE game_id=?1 AND kind=?2 AND source='user'", params![id, kind]).map_err(|e| e.to_string())?;
    Ok(())
}

// ----- IGDB -----

#[tauri::command(async)]
pub fn igdb_search(s: State<'_, AppState>, query: String) -> Res<Vec<crate::igdb::Suggestion>> {
    let (Some(id), Some(secret)) = (secrets::get(secrets::IGDB_ID), secrets::get(secrets::IGDB_SECRET)) else {
        return Err("Falta el ID y el secreto de IGDB (Ajustes → Cuentas y claves).".into());
    };
    s.igdb.search(&s.net, &id, &secret, &query).map_err(scrub)
}

// ----- sincronización incremental -----

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncAll {
    pub steam: Option<steam::SyncReport>,
    pub epic: Option<epic::SyncReport>,
    pub errors: Vec<String>,
    pub skipped: bool,
}

/// ¿Toca sincronizar? Solo cuando pasó el intervalo (6 h por defecto) desde la última vez.
pub fn due(last: Option<&str>, hours: i64) -> bool {
    match last {
        None => true,
        Some(t) => !steam::is_fresh(t, hours),
    }
}

fn run_sync(app: &AppHandle, s: &State<'_, AppState>, force: bool) -> Res<SyncAll> {
    let c = conn(s)?;
    let hours = db::get_setting(&c, "syncHours").and_then(|h| h.parse::<i64>().ok()).unwrap_or(6).clamp(1, 168);
    if !force && !due(db::get_setting(&c, "last_sync_all").as_deref(), hours) {
        return Ok(SyncAll { skipped: true, ..Default::default() });
    }
    let mut out = SyncAll::default();
    if secrets::has(secrets::STEAM_KEY) && db::get_setting(&c, "steamId").is_some() {
        match crate::cmd_steam::steam_sync_inner(app, s) {
            Ok(r) => out.steam = Some(r),
            Err(e) => out.errors.push(format!("Steam: {e}")),
        }
    }
    let l = epic::Legendary::new(&s.paths.data);
    if db::get_setting(&c, "epicEnabled").as_deref() == Some("true") && l.installed() && l.logged_in() {
        let mut c2 = conn(s)?;
        let _ = app.emit("sync-progress", serde_json::json!({ "task": "epic", "done": 0, "total": 1 }));
        match epic::fetch_library(&l).and_then(|(g, i)| epic::sync_library(&mut c2, &g, &i)) {
            Ok(r) => {
                let _ = db::set_setting(&c2, "epic_synced_at", &lib::now_iso());
                out.epic = Some(r);
            }
            Err(e) => out.errors.push(format!("Epic: {e}")),
        }
    }
    // Solo se anota la fecha si hubo algo que sincronizar y salió bien: un fallo de red no retrasa el siguiente intento.
    if out.errors.is_empty() && (out.steam.is_some() || out.epic.is_some()) {
        db::set_setting(&c, "last_sync_all", &lib::now_iso())?;
    }
    let _ = app.emit("sync-progress", serde_json::json!({ "task": "done", "done": 1, "total": 1 }));
    Ok(out)
}

/// Sincronización manual (botón) o al abrir (`force = false`: solo si toca).
#[tauri::command(async)]
pub fn sync_all(app: AppHandle, s: State<'_, AppState>, force: bool) -> Res<SyncAll> {
    run_sync(&app, &s, force)
}

// ----- registro de red -----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetEntry {
    pub ts: String,
    pub host: String,
    pub kind: String,
    pub status: i64,
    pub bytes: i64,
}

#[tauri::command(async)]
pub fn net_log(s: State<'_, AppState>, limit: Option<i64>) -> Res<Vec<NetEntry>> {
    let c = conn(&s)?;
    let mut st = c.prepare("SELECT ts, host, kind, status, bytes FROM request_log ORDER BY id DESC LIMIT ?1").map_err(|e| e.to_string())?;
    let rows = st
        .query_map([limit.unwrap_or(50).clamp(1, 500)], |r| Ok(NetEntry { ts: r.get(0)?, host: r.get(1)?, kind: r.get(2)?, status: r.get(3)?, bytes: r.get(4)? }))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_toca_sincronizar_pasado_el_intervalo() {
        assert!(due(None, 6));
        let now = lib::now_iso();
        assert!(!due(Some(&now), 6), "recién sincronizado: cero peticiones al abrir");
        assert!(due(Some("2020-01-01T00:00:00Z"), 6));
        assert!(due(Some("basura"), 6));
    }

    #[test]
    fn claves_con_formato_raro_se_rechazan() {
        assert!(clean_key("abcd1234efgh").is_ok());
        assert!(clean_key("corta").is_err());
        assert!(clean_key("con espacios dentro 123").is_err());
        assert!(clean_key("a;b'c\"d12345678").is_err());
    }
}
