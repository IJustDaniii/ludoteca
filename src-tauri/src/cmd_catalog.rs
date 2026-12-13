//! Comandos del asistente «Añadir juego»: buscar, previsualizar y añadir con todo descargado.

use crate::catalog::{self, Hit, Info, Keys};
use crate::commands::AppState;
use crate::secrets;
use crate::{cmd_media, db, imgcache, scanner, steam, vdf};
use rusqlite::Connection;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

type Res<T> = Result<T, String>;

fn conn(s: &AppState) -> Res<Connection> {
    let c = Connection::open(&s.paths.db).map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
    c.execute_batch("PRAGMA foreign_keys=ON;").map_err(|e| e.to_string())?;
    Ok(c)
}

fn lang(c: &Connection) -> String {
    match db::get_setting(c, "lang").as_deref() {
        Some("en") => "en".into(),
        _ => "es".into(),
    }
}

#[tauri::command(async)]
pub fn catalog_search(s: State<'_, AppState>, query: String) -> Res<Vec<Hit>> {
    let c = conn(&s)?;
    let key = secrets::get(secrets::SGDB_KEY);
    let found = catalog::search(&s.net, key.as_deref(), &query, &lang(&c));
    found.map_err(|e| secrets::scrub(&e, &[key.as_deref().unwrap_or("")]))
}

#[tauri::command(async)]
pub fn catalog_info(s: State<'_, AppState>, hit: Hit) -> Res<Info> {
    let c = conn(&s)?;
    let key = secrets::get(secrets::SGDB_KEY);
    let igdb = match (hit.source.as_str(), secrets::get(secrets::IGDB_ID), secrets::get(secrets::IGDB_SECRET)) {
        ("steam", ..) => None,
        (_, Some(id), Some(secret)) => s.igdb.search(&s.net, &id, &secret, &hit.name).ok().and_then(|v| v.into_iter().next()),
        _ => None,
    };
    catalog::info(&s.net, &c, &hit, Keys { sgdb: key.as_deref(), igdb }, &lang(&c)).map_err(|e| secrets::scrub(&e, &[key.as_deref().unwrap_or("")]))
}

/// Añade (o identifica) el juego y baja en el momento su ficha, sus imágenes y sus logros.
#[tauri::command(async)]
pub fn catalog_add(app: AppHandle, s: State<'_, AppState>, info: Info, exe_path: Option<String>, target: Option<String>) -> Res<String> {
    let exe = match exe_path.as_deref().filter(|p| !p.trim().is_empty()) {
        Some(p) => Some(scanner::validate_exe(p)?.to_string_lossy().into_owned()),
        None => None,
    };
    let step = |phase: &str| {
        let _ = app.emit("catalog-progress", phase);
    };
    let mut c = conn(&s)?;
    let id = catalog::apply(&mut c, &info, exe.as_deref(), target.as_deref())?;
    // A partir de aquí el juego ya está guardado: lo que falle por red se completa en el siguiente arranque.
    if let Some(appid) = steam::appid_of(&c, &id) {
        let store_lang = if lang(&c) == "en" { "english" } else { "spanish" };
        step("info");
        let tags = steam::tag_names(&s.net, &c, store_lang);
        if let Ok(items) = steam::fetch_items(&s.net, &[appid], store_lang) {
            let _ = steam::apply_items(&c, &items, &tags);
        }
        if let Ok(d) = steam::fetch_details(&s.net, appid, store_lang) {
            let _ = steam::apply_details(&c, appid, &d);
        }
        step("achievements");
        let creds = secrets::get(secrets::STEAM_KEY).zip(db::get_setting(&c, "steamId"));
        let _ = steam::refresh_achievements(&s.net, &mut c, creds.as_ref().map(|(k, i)| (k.as_str(), i.as_str())), &id, appid, store_lang);
    }
    step("images");
    let dir = cmd_media::cache_dir(&s);
    let root = vdf::steam_root();
    for kind in ["icon", "cover", "banner", "logo"] {
        let _ = imgcache::image_for(&s.net, &c, &dir, &id, kind, root.as_deref());
    }
    let mut st = c.prepare("SELECT icon FROM achievements WHERE game_id=?1 AND icon IS NOT NULL UNION SELECT icon_gray FROM achievements WHERE game_id=?1 AND icon_gray IS NOT NULL").map_err(|e| e.to_string())?;
    let urls: Vec<String> = st.query_map([&id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.filter_map(Result::ok).collect();
    drop(st);
    let budget = imgcache::budget_bytes(&c);
    for u in urls.iter().filter(|u| imgcache::allowed_url(u)) {
        if imgcache::cached(&c, &dir, u, "icon").is_none() {
            let _ = imgcache::fetch_and_store(&s.net, &c, &dir, u, "icon", budget);
        }
    }
    Ok(id)
}
