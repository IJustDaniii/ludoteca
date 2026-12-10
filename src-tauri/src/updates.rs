//! Actualización automática: comprobar, descargar en segundo plano e instalar
//! al cerrar o al pulsar «Reiniciar».

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Default)]
struct Pending {
    version: Option<String>,
    bytes: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct UpdateState(Mutex<Pending>);

#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
    ready: bool,
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Comprueba si hay versión nueva y, si `download` es true, la descarga a memoria.
#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    state: State<'_, UpdateState>,
    download: bool,
) -> Result<Option<UpdateInfo>, String> {
    let Some(update) = app.updater().map_err(err)?.check().await.map_err(err)? else {
        return Ok(None);
    };
    let version = update.version.clone();
    let notes = update.body.clone();

    let already = {
        let p = state.0.lock().unwrap();
        p.version.as_deref() == Some(version.as_str()) && p.bytes.is_some()
    };
    let mut ready = already;
    if download && !already {
        let bytes = update.download(|_, _| {}, || {}).await.map_err(err)?;
        let mut p = state.0.lock().unwrap();
        p.version = Some(version.clone());
        p.bytes = Some(bytes);
        ready = true;
    }
    Ok(Some(UpdateInfo { version, notes, ready }))
}

pub fn has_pending(app: &AppHandle) -> bool {
    app.state::<UpdateState>().0.lock().unwrap().bytes.is_some()
}

/// Instala lo descargado. En Windows el proceso termina al lanzar el instalador.
pub async fn install(app: &AppHandle, restart: bool) -> Result<(), String> {
    let (version, bytes) = {
        let st = app.state::<UpdateState>();
        let mut p = st.0.lock().unwrap();
        match (p.version.clone(), p.bytes.take()) {
            (Some(v), Some(b)) => (v, b),
            _ => return Err("No hay ninguna actualización descargada".into()),
        }
    };
    let update = app
        .updater_builder()
        .restart_after_install(restart)
        .build()
        .map_err(err)?
        .check()
        .await
        .map_err(err)?
        .ok_or("La actualización ya no está disponible")?;
    if update.version != version {
        return Err("La versión publicada cambió; vuelve a comprobar".into());
    }
    update.install(bytes).map_err(err)
}

#[tauri::command]
pub async fn install_update(app: AppHandle, restart: bool) -> Result<(), String> {
    install(&app, restart).await
}
