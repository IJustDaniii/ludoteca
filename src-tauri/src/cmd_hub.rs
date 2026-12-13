//! Comandos de la ficha y del marco de la ventana: noticias, amigos, DLC, perfil, estado local de
//! Steam (leído de sus archivos, sin red) y apertura de enlaces permitidos.

use crate::commands::AppState;
use crate::{db, hub, secrets, steam, vdf};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tauri::State;

type Res<T> = Result<T, String>;

const LANG: &str = "spanish";
const ID64_BASE: u64 = 76_561_197_960_265_728;

fn conn(s: &State<'_, AppState>) -> Res<Connection> {
    let c = Connection::open(&s.paths.db).map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
    Ok(c)
}

fn appid(c: &Connection, id: &str) -> Option<u32> {
    steam::appid_of(c, id)
}

fn creds(c: &Connection) -> Option<(String, String)> {
    secrets::get(secrets::STEAM_KEY).zip(db::get_setting(c, "steamId"))
}

fn clean(msg: String) -> String {
    match secrets::get(secrets::STEAM_KEY) {
        Some(k) => secrets::scrub(&msg, &[&k]),
        None => msg,
    }
}

#[tauri::command(async)]
pub fn game_events(s: State<'_, AppState>, id: String) -> Res<Vec<hub::Event>> {
    let c = conn(&s)?;
    let Some(a) = appid(&c, &id) else { return Ok(vec![]) };
    hub::events(&s.net, &c, a, LANG)
}

#[tauri::command(async)]
pub fn game_friends(s: State<'_, AppState>, id: String) -> Res<Option<hub::Friends>> {
    let c = conn(&s)?;
    let (Some(a), Some((key, sid))) = (appid(&c, &id), creds(&c)) else { return Ok(None) };
    hub::friends(&s.net, &c, &key, &sid, a).map(Some).map_err(clean)
}

#[tauri::command(async)]
pub fn friend_counts(s: State<'_, AppState>) -> Res<HashMap<u32, u32>> {
    hub::friend_counts(&conn(&s)?)
}

#[tauri::command(async)]
pub fn game_dlc(s: State<'_, AppState>, id: String) -> Res<Vec<hub::Dlc>> {
    let c = conn(&s)?;
    let Some(a) = appid(&c, &id) else { return Ok(vec![]) };
    hub::dlc(&s.net, &c, a, LANG)
}

#[tauri::command(async)]
pub fn steam_profile(s: State<'_, AppState>) -> Res<Option<hub::Person>> {
    let c = conn(&s)?;
    let Some((key, sid)) = creds(&c) else { return Ok(None) };
    hub::profile(&s.net, &c, &key, &sid).map_err(clean)
}

#[derive(Serialize, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocalSteam {
    /// Juegos con actualización pendiente o descargándose.
    pub queued: Vec<u32>,
    /// Juegos con archivos sincronizados en Steam Cloud.
    pub cloud: Vec<u32>,
    /// Actualizados en las últimas 24 horas.
    pub downloaded: usize,
}

fn manifests(folders: &[std::path::PathBuf], now: u64, out: &mut LocalSteam) {
    for f in folders {
        let Ok(rd) = std::fs::read_dir(f.join("steamapps")) else { continue };
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().to_string();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(ent.path()) else { continue };
            let Ok(root) = vdf::parse(&text) else { continue };
            let Some(st) = root.get("AppState") else { continue };
            let num = |k: &str| st.str(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let flags = num("StateFlags");
            // 2 actualización necesaria, 512 en pausa, 1024 iniciada, 1048576 descargando.
            if flags & (2 | 512 | 1024 | 1_048_576) != 0 {
                out.queued.push(num("appid") as u32);
            } else if now.saturating_sub(num("LastUpdated")) < 86_400 {
                out.downloaded += 1;
            }
        }
    }
}

fn cloud_apps(root: &Path, steamid: &str) -> Vec<u32> {
    let Some(account) = steamid.parse::<u64>().ok().and_then(|id| id.checked_sub(ID64_BASE)) else { return vec![] };
    let Ok(rd) = std::fs::read_dir(root.join("userdata").join(account.to_string())) else { return vec![] };
    rd.flatten()
        .filter(|e| e.path().join("remotecache.vdf").is_file())
        .filter_map(|e| e.file_name().to_string_lossy().parse().ok())
        .collect()
}

#[tauri::command(async)]
pub fn steam_local(s: State<'_, AppState>) -> Res<LocalSteam> {
    let c = conn(&s)?;
    let mut out = LocalSteam::default();
    let Some(root) = vdf::steam_root() else { return Ok(out) };
    let text = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    manifests(&vdf::library_folders(&text, &root), now, &mut out);
    if let Some(sid) = db::get_setting(&c, "steamId") {
        out.cloud = cloud_apps(&root, &sid);
    }
    Ok(out)
}

/// Solo páginas de Steam, el repositorio de la app y unas pocas órdenes del cliente de Steam.
pub fn link_allowed(url: &str) -> bool {
    const PREFIXES: [&str; 4] = ["https://store.steampowered.com/", "https://steamcommunity.com/", "https://help.steampowered.com/", "https://github.com/IJustDaniii/ludoteca"];
    const CLIENT: [&str; 4] = ["steam://open/friends", "steam://open/downloads", "steam://open/bigpicture", "steam://open/games"];
    url.chars().all(|c| c.is_ascii_graphic() && c != '"') && (PREFIXES.iter().any(|p| url.starts_with(p)) || CLIENT.contains(&url))
}

#[tauri::command(async)]
pub fn open_link(url: String) -> Res<()> {
    if !link_allowed(&url) {
        return Err("Enlace no permitido".into());
    }
    std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(&url).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_abre_enlaces_permitidos() {
        assert!(link_allowed("https://store.steampowered.com/app/730"));
        assert!(link_allowed("steam://open/friends"));
        assert!(!link_allowed("https://store.steampowered.com.evil.test/"));
        assert!(!link_allowed("steam://run/730"));
        assert!(!link_allowed("file:///C:/Windows/System32/cmd.exe"));
    }

    #[test]
    fn lee_la_cola_de_actualizaciones() {
        let d = tempfile::tempdir().unwrap();
        let apps = d.path().join("steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("appmanifest_1.acf"), "\"AppState\" { \"appid\" \"1\" \"StateFlags\" \"6\" }").unwrap();
        std::fs::write(apps.join("appmanifest_2.acf"), "\"AppState\" { \"appid\" \"2\" \"StateFlags\" \"4\" \"LastUpdated\" \"1000\" }").unwrap();
        let mut out = LocalSteam::default();
        manifests(&[d.path().to_path_buf()], 1500, &mut out);
        assert_eq!(out, LocalSteam { queued: vec![1], cloud: vec![], downloaded: 1 });
    }
}
