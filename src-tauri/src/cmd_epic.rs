//! Comandos de Epic. Todo es opcional: con la integración desactivada no se descarga ni se ejecuta nada.

use crate::commands::AppState;
use crate::db;
use crate::epic::{self, Legendary};
use rusqlite::Connection;
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

type Res<T> = Result<T, String>;

fn conn(s: &State<'_, AppState>) -> Res<Connection> {
    let c = Connection::open(&s.paths.db).map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
    Ok(c)
}

fn enabled(c: &Connection) -> bool {
    db::get_setting(c, "epicEnabled").as_deref() == Some("true")
}

fn gate(s: &State<'_, AppState>) -> Res<(Connection, Legendary)> {
    let c = conn(s)?;
    if !enabled(&c) {
        return Err("La integración con Epic está desactivada (Ajustes → Cuentas y claves).".into());
    }
    Ok((c, Legendary::new(&s.paths.data)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicStatus {
    pub enabled: bool,
    pub installed: bool,
    pub logged_in: bool,
    pub version: &'static str,
    pub synced_at: Option<String>,
}

#[tauri::command(async)]
pub fn epic_status(s: State<'_, AppState>) -> Res<EpicStatus> {
    let c = conn(&s)?;
    let l = Legendary::new(&s.paths.data);
    Ok(EpicStatus { enabled: enabled(&c), installed: l.installed(), logged_in: l.logged_in(), version: epic::VERSION, synced_at: db::get_setting(&c, "epic_synced_at") })
}

#[tauri::command(async)]
pub fn epic_set_enabled(s: State<'_, AppState>, enabled: bool) -> Res<()> {
    let c = conn(&s)?;
    db::set_setting(&c, "epicEnabled", if enabled { "true" } else { "false" })
}

/// Descarga `legendary` (versión fija, SHA-256 verificado) si todavía no está.
#[tauri::command(async)]
pub fn epic_install(s: State<'_, AppState>) -> Res<()> {
    let (_c, l) = gate(&s)?;
    if l.installed() {
        return Ok(());
    }
    l.install(&s.net)
}

/// Abre en el navegador la página de inicio de sesión de Epic. La contraseña solo se escribe allí.
#[tauri::command(async)]
pub fn epic_open_login(s: State<'_, AppState>) -> Res<()> {
    let _ = gate(&s)?;
    std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(epic::LOGIN_URL).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Completa el inicio de sesión con el código que Epic enseña en el navegador.
#[tauri::command(async)]
pub fn epic_login(s: State<'_, AppState>, pasted: String) -> Res<()> {
    let (_c, l) = gate(&s)?;
    let code = epic::extract_code(&pasted).ok_or("No encuentro el código. Pega el texto que enseña Epic (o solo el valor de authorizationCode).")?;
    let out = l.run(&["auth", "--code", &code], Duration::from_secs(90))?;
    if !out.ok {
        return Err("Epic no aceptó el código (caduca en pocos minutos). Pide uno nuevo e inténtalo otra vez.".into());
    }
    if !l.logged_in() {
        return Err("legendary no guardó la sesión. Inténtalo de nuevo.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn epic_logout(s: State<'_, AppState>) -> Res<()> {
    Legendary::new(&s.paths.data).logout();
    Ok(())
}

#[tauri::command(async)]
pub fn epic_sync(app: AppHandle, s: State<'_, AppState>) -> Res<epic::SyncReport> {
    let (mut c, l) = gate(&s)?;
    let _ = app.emit("sync-progress", serde_json::json!({ "task": "epic", "done": 0, "total": 1 }));
    let r = (|| {
        let (games, installed) = epic::fetch_library(&l)?;
        let rep = epic::sync_library(&mut c, &games, &installed)?;
        db::set_setting(&c, "epic_synced_at", &db::library::now_iso())?;
        Ok(rep)
    })();
    let _ = app.emit("sync-progress", serde_json::json!({ "task": "epic", "done": 1, "total": 1 }));
    r
}

/// Al abrir una ficha de Epic: logros (máx. cada 24 h). Si la integración está apagada o falla, se queda lo guardado.
#[tauri::command(async)]
pub fn epic_refresh_game(s: State<'_, AppState>, id: String, force: Option<bool>) -> Res<bool> {
    let (mut c, l) = gate(&s)?;
    if !l.installed() || !l.logged_in() {
        return Ok(false);
    }
    epic::refresh_achievements(&l, &mut c, &id, force.unwrap_or(false))
}
