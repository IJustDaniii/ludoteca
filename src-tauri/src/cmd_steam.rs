//! Comandos de Steam. Usan su propia conexión SQLite (modo WAL) para no bloquear la interfaz
//! mientras esperan a la red, y nunca devuelven la clave de API.

use crate::commands::AppState;
use crate::db::{self, library as lib};
use crate::{secrets, steam, vdf};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

type Res<T> = Result<T, String>;

const LANG: &str = "spanish";

fn conn(s: &State<'_, AppState>) -> Res<Connection> {
    let c = Connection::open(&s.paths.db).map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
    Ok(c)
}

fn clean(msg: String) -> String {
    match secrets::get(secrets::STEAM_KEY) {
        Some(k) => secrets::scrub(&msg, &[&k]),
        None => msg,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamStatus {
    pub has_key: bool,
    pub steam_id: Option<String>,
    pub applist_size: i64,
    pub applist_at: Option<String>,
    pub synced_at: Option<String>,
    pub installed_found: usize,
}

#[tauri::command(async)]
pub fn steam_status(s: State<'_, AppState>) -> Res<SteamStatus> {
    let c = conn(&s)?;
    Ok(SteamStatus {
        has_key: secrets::has(secrets::STEAM_KEY),
        steam_id: db::get_setting(&c, "steamId"),
        applist_size: steam::applist_size(&c),
        applist_at: db::get_setting(&c, "steam_applist_at"),
        synced_at: db::get_setting(&c, "steam_synced_at"),
        installed_found: 0,
    })
}

#[tauri::command(async)]
pub fn steam_set_key(key: String) -> Res<()> {
    let k = key.trim();
    if !secrets::valid_steam_key(k) {
        return Err("La clave de Steam son 32 caracteres (números y letras A-F). Cópiala entera de steamcommunity.com/dev/apikey.".into());
    }
    secrets::set(secrets::STEAM_KEY, k)
}

#[tauri::command(async)]
pub fn steam_clear_key() {
    secrets::delete(secrets::STEAM_KEY);
}

fn open_browser(url: &str) {
    // Solo se abre el inicio de sesión de Steam.
    if url.starts_with("https://steamcommunity.com/openid/login?") {
        let _ = std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(url).spawn();
    }
}

/// Conexión por OpenID: el inicio de sesión ocurre en el navegador, Ludoteca solo recibe el SteamID.
#[tauri::command(async)]
pub fn steam_login(s: State<'_, AppState>) -> Res<String> {
    let id = steam::login(&s.net, &open_browser).map_err(clean)?;
    let c = conn(&s)?;
    db::set_setting(&c, "steamId", &id)?;
    Ok(id)
}

#[tauri::command(async)]
pub fn steam_logout(s: State<'_, AppState>) -> Res<()> {
    let c = conn(&s)?;
    c.execute("DELETE FROM settings WHERE key='steamId'", []).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub task: String,
    pub done: usize,
    pub total: usize,
}

fn progress(app: &AppHandle, task: &str, done: usize, total: usize) {
    let _ = app.emit("sync-progress", Progress { task: task.into(), done, total });
}

/// Sincroniza la biblioteca: juegos y horas, instalados y metadatos de los juegos que lo necesiten.
#[tauri::command(async)]
pub fn steam_sync(app: AppHandle, s: State<'_, AppState>) -> Res<steam::SyncReport> {
    steam_sync_inner(&app, &s)
}

pub fn steam_sync_inner(app: &AppHandle, s: &State<'_, AppState>) -> Res<steam::SyncReport> {
    let key = secrets::get(secrets::STEAM_KEY).ok_or("Falta la clave de la Web API de Steam (Ajustes → Steam).")?;
    let mut c = conn(s)?;
    let sid = db::get_setting(&c, "steamId").ok_or("Conecta primero tu cuenta de Steam (Ajustes → Steam).")?;
    progress(app, "steam", 0, 1);
    let result = (|| -> Res<steam::SyncReport> {
        let owned = steam::owned_games(&s.net, &key, &sid)?;
        let installed = vdf::detect_installed();
        let rep = steam::sync_library(&mut c, &owned, &installed)?;
        db::set_setting(&c, "steam_synced_at", &lib::now_iso())?;
        // Metadatos: solo juegos sin datos o con datos de más de 30 días, por lotes de 100.
        let need: Vec<u32> = owned.iter().map(|o| o.appid).filter(|a| !meta_fresh(&c, *a)).collect();
        let tags = if need.is_empty() { Default::default() } else { steam::tag_names(&s.net, &c, LANG) };
        let total = need.len();
        for (i, chunk) in need.chunks(100).enumerate() {
            progress(app, "steam", i * 100, total);
            if let Ok(items) = steam::fetch_items(&s.net, chunk, LANG) {
                steam::apply_items(&c, &items, &tags)?;
            }
        }
        Ok(rep)
    })();
    progress(app, "steam", 1, 1);
    result.map_err(clean)
}

fn meta_fresh(c: &Connection, appid: u32) -> bool {
    c.query_row("SELECT fetched_at FROM steam_assets WHERE appid=?1", [appid], |r| r.get::<_, String>(0)).map(|t| steam::is_fresh(&t, steam::META_TTL_DAYS * 24)).unwrap_or(false)
}

/// Al abrir una ficha: pide solo lo caducado (detalles 30 días, logros 24 h). Sin cambios no hay peticiones.
#[tauri::command(async)]
pub fn steam_refresh_game(s: State<'_, AppState>, id: String, force: Option<bool>) -> Res<steam::RefreshReport> {
    let mut c = conn(&s)?;
    let creds = secrets::get(secrets::STEAM_KEY).zip(db::get_setting(&c, "steamId"));
    let r = steam::refresh_game(&s.net, &mut c, creds.as_ref().map(|(k, i)| (k.as_str(), i.as_str())), &id, LANG, force.unwrap_or(false));
    r.map_err(clean)
}

#[tauri::command(async)]
pub fn steam_applist_sync(app: AppHandle, s: State<'_, AppState>) -> Res<usize> {
    let key = secrets::get(secrets::STEAM_KEY).ok_or("Falta la clave de la Web API de Steam (Ajustes → Steam).")?;
    let mut c = conn(&s)?;
    progress(&app, "catalog", 0, 1);
    let r = steam::sync_applist(&s.net, &mut c, &key).map_err(clean);
    progress(&app, "catalog", 1, 1);
    r
}

#[tauri::command(async)]
pub fn steam_candidates(s: State<'_, AppState>, query: String) -> Res<Vec<steam::Candidate>> {
    let c = conn(&s)?;
    Ok(steam::candidates(&c, &query, 8))
}

/// Asocia (o desasocia con `null`) un juego con un appid de Steam y trae sus metadatos.
#[tauri::command(async)]
pub fn steam_associate(s: State<'_, AppState>, id: String, appid: Option<u32>) -> Res<()> {
    let mut c = conn(&s)?;
    lib::save_edit(&c, &id, &serde_json::json!({ "steamAppid": appid }))?;
    if let Some(a) = appid {
        let tags = steam::tag_names(&s.net, &c, LANG);
        if let Ok(items) = steam::fetch_items(&s.net, &[a], LANG) {
            steam::apply_items(&c, &items, &tags)?;
        }
        // Lista de logros (nombre, descripción, icono, rareza) para marcar a mano.
        let _ = steam::refresh_game(&s.net, &mut c, None, &id, LANG, true);
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoMatch {
    pub matched: usize,
    pub unresolved: usize,
}

/// Asocia solos los juegos locales con coincidencia clara; el resto queda para elegir a mano.
#[tauri::command(async)]
pub fn steam_auto_match(s: State<'_, AppState>) -> Res<AutoMatch> {
    let c = conn(&s)?;
    let (done, unresolved) = steam::auto_match(&c)?;
    let ids: Vec<u32> = done.iter().map(|(_, a)| *a).collect();
    if !ids.is_empty() {
        let tags = steam::tag_names(&s.net, &c, LANG);
        for chunk in ids.chunks(100) {
            if let Ok(items) = steam::fetch_items(&s.net, chunk, LANG) {
                steam::apply_items(&c, &items, &tags)?;
            }
        }
    }
    Ok(AutoMatch { matched: done.len(), unresolved })
}

#[tauri::command(async)]
pub fn steam_image_options(s: State<'_, AppState>, id: String) -> Res<Value> {
    let c = conn(&s)?;
    Ok(steam::appid_of(&c, &id).map(|a| steam::image_options(&c, a)).unwrap_or(Value::Null))
}

#[tauri::command(async)]
pub fn steam_screenshots(s: State<'_, AppState>, id: String) -> Res<Vec<String>> {
    let c = conn(&s)?;
    Ok(steam::appid_of(&c, &id).map(|a| steam::screenshots(&c, a)).unwrap_or_default())
}

/// Abre la instalación del juego en el cliente de Steam.
#[tauri::command(async)]
pub fn install_game(s: State<'_, AppState>, id: String) -> Res<()> {
    let c = conn(&s)?;
    if let Some(appid) = steam::appid_of(&c, &id) {
        return crate::commands::open_store_url(&format!("steam://install/{appid}"));
    }
    let epic: Option<String> = c.query_row("SELECT external_id FROM sources WHERE game_id=?1 AND platform='epic'", [&id], |r| r.get(0)).ok();
    match epic {
        Some(app) if crate::epic::valid_app_name(&app) => crate::commands::open_store_url(&format!("com.epicgames.launcher://apps/{app}?action=install")),
        _ => Err("Este juego no está asociado a Steam ni a Epic".into()),
    }
}
