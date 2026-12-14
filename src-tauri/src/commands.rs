//! Comandos que expone la app a la interfaz. Todos validan sus entradas: la interfaz nunca
//! pasa rutas de ejecutables para lanzar, solo identificadores de juegos ya registrados.

use crate::db::{self, library as lib};
use crate::scanner::{self, Candidate, InboxItem};
use crate::tracker;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

pub struct Paths {
    pub data: PathBuf,
    pub db: PathBuf,
    pub images: PathBuf,
    pub backups: PathBuf,
    pub tmp: PathBuf,
}

impl Paths {
    pub fn new(data: PathBuf) -> Self {
        Paths { db: data.join("ludoteca.db"), images: data.join("userimages"), backups: data.join("backups"), tmp: data.join("tmp"), data }
    }
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub paths: Paths,
    /// Juegos en marcha: id → inicio (ISO).
    pub running: Mutex<HashMap<String, String>>,
    /// Única salida a la red (ritmo por servidor y registro de peticiones).
    pub net: crate::net::Net,
    pub igdb: crate::igdb::Igdb,
    /// Imágenes que ya fallaron en esta sesión (no se reintentan).
    pub failed_images: Mutex<std::collections::HashSet<String>>,
}

type Res<T> = Result<T, String>;

fn with_db<T>(s: &State<'_, AppState>, f: impl FnOnce(&mut Connection) -> Res<T>) -> Res<T> {
    let mut g = s.db.lock().map_err(|_| "base de datos bloqueada".to_string())?;
    f(&mut g)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub data_dir: String,
    pub images_dir: String,
    pub version: String,
}

#[tauri::command(async)]
pub fn app_info(app: AppHandle, s: State<'_, AppState>) -> AppInfo {
    AppInfo { data_dir: s.paths.data.to_string_lossy().into(), images_dir: s.paths.images.to_string_lossy().into(), version: app.package_info().version.to_string() }
}

#[tauri::command(async)]
pub fn library(s: State<'_, AppState>) -> Res<Vec<lib::GameDto>> {
    with_db(&s, |c| lib::library(c))
}

#[tauri::command(async)]
pub fn game_detail(s: State<'_, AppState>, id: String) -> Res<lib::Detail> {
    let cache = s.paths.data.join("imgcache");
    with_db(&s, |c| {
        let mut d = lib::detail(c, &id)?;
        // Los iconos de logros ya precargados se sirven desde el disco (sin conexión también).
        let local = |u: &mut Option<String>| {
            if let Some(p) = u.as_deref().and_then(|x| crate::imgcache::cached(c, &cache, x, "icon")) {
                *u = Some(p.to_string_lossy().to_string());
            }
        };
        for a in &mut d.achievements {
            local(&mut a.icon);
            local(&mut a.icon_gray);
        }
        Ok(d)
    })
}

#[tauri::command(async)]
pub fn delete_game(s: State<'_, AppState>, id: String) -> Res<()> {
    let imgs = with_db(&s, |c| {
        let imgs: Vec<String> = c
            .query_row("SELECT COALESCE(cover,''), COALESCE(banner,''), COALESCE(logo,'') FROM edits WHERE game_id = ?1", [&id], |r| Ok(vec![r.get(0)?, r.get(1)?, r.get(2)?]))
            .unwrap_or_default();
        lib::delete_game(c, &id)?;
        Ok(imgs)
    })?;
    for n in imgs.into_iter().filter(|n| !n.is_empty()) {
        crate::images::remove_user_image(&s.paths.images, &n);
    }
    Ok(())
}

/// Guarda ediciones. Valida las rutas antes de guardarlas.
#[tauri::command(async)]
pub fn save_edit(s: State<'_, AppState>, id: String, mut patch: Value) -> Res<()> {
    if let Some(obj) = patch.as_object_mut() {
        // Las imágenes solo se cambian con set_game_image.
        for k in ["cover", "banner", "logo"] {
            obj.remove(k);
        }
        if let Some(p) = obj.get("exePath").and_then(Value::as_str) {
            let exe = scanner::validate_exe(p)?;
            obj.insert("exePath".into(), Value::String(exe.to_string_lossy().into()));
        }
        if let Some(p) = obj.get("workDir").and_then(Value::as_str)
            && !p.trim().is_empty()
        {
            let d = scanner::validate_dir(p)?;
            obj.insert("workDir".into(), Value::String(d.to_string_lossy().into()));
        }
    }
    with_db(&s, |c| lib::save_edit(c, &id, &patch))
}

fn pick(app: &AppHandle, name: &str, exts: &[&str]) -> Option<PathBuf> {
    app.dialog().file().add_filter(name, exts).blocking_pick_file().and_then(|f| f.into_path().ok())
}

#[tauri::command(async)]
pub fn pick_exe(app: AppHandle) -> Option<String> {
    pick(&app, "Ejecutables", &["exe", "bat", "cmd"]).map(|p| p.to_string_lossy().into())
}

/// Elige una imagen propia con el diálogo del sistema, la reduce a ≤ 1200 px y la guarda como WebP.
#[tauri::command(async)]
pub fn set_game_image(app: AppHandle, s: State<'_, AppState>, id: String, kind: String) -> Res<Option<String>> {
    if !crate::images::kind_ok(&kind) {
        return Err("tipo de imagen desconocido".into());
    }
    let Some(src) = pick(&app, "Imágenes", &["png", "jpg", "jpeg", "webp", "bmp"]) else { return Ok(None) };
    let name = crate::images::save_user_image(&src, &s.paths.images, &id, &kind)?;
    let old: Option<String> = with_db(&s, |c| {
        let old = c.query_row(&format!("SELECT {kind} FROM edits WHERE game_id = ?1"), [&id], |r| r.get::<_, Option<String>>(0)).ok().flatten();
        lib::save_edit(c, &id, &serde_json::json!({ kind.clone(): name }))?;
        Ok(old)
    })?;
    if let Some(o) = old {
        crate::images::remove_user_image(&s.paths.images, &o);
    }
    Ok(Some(name))
}

#[tauri::command(async)]
pub fn clear_game_image(s: State<'_, AppState>, id: String, kind: String) -> Res<()> {
    if !crate::images::kind_ok(&kind) {
        return Err("tipo de imagen desconocido".into());
    }
    let old: Option<String> = with_db(&s, |c| {
        let old = c.query_row(&format!("SELECT {kind} FROM edits WHERE game_id = ?1"), [&id], |r| r.get::<_, Option<String>>(0)).ok().flatten();
        lib::save_edit(c, &id, &serde_json::json!({ kind.clone(): Value::Null }))?;
        Ok(old)
    })?;
    if let Some(o) = old {
        crate::images::remove_user_image(&s.paths.images, &o);
    }
    Ok(())
}

// ----- Lanzar y rastrear -----

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GameState {
    id: String,
    running: bool,
    minutes: i64,
}

#[tauri::command(async)]
pub fn running_games(s: State<'_, AppState>) -> Vec<String> {
    s.running.lock().map(|r| r.keys().cloned().collect()).unwrap_or_default()
}

/// Abre una URL de protocolo de una tienda (steam://, com.epicgames.launcher://) con el sistema.
pub fn open_store_url(url: &str) -> Res<()> {
    if !(url.starts_with("steam://") || url.starts_with("com.epicgames.launcher://")) {
        return Err("protocolo no permitido".into());
    }
    std::process::Command::new("explorer.exe").arg(url).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command(async)]
pub fn launch_game(app: AppHandle, s: State<'_, AppState>, id: String) -> Res<()> {
    if s.running.lock().map_err(|_| "estado bloqueado".to_string())?.contains_key(&id) {
        return Err("El juego ya está en marcha".into());
    }
    let local = with_db(&s, |c| lib::local_launch_info(c, &id))?;
    if let Some(info) = local {
        // Se vuelve a validar al lanzar: el archivo pudo borrarse o cambiar de sitio.
        let exe = scanner::validate_exe(&info.exe).map_err(|e| format!("No se puede lanzar: {e}"))?;
        let work = if info.work_dir.trim().is_empty() { exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("C:\\")) } else { scanner::validate_dir(&info.work_dir)? };
        let tracked = tracker::launch(&exe.to_string_lossy(), &info.args, &work).map_err(|e| e.to_string())?;
        let start = lib::now_iso();
        s.running.lock().map_err(|_| "estado bloqueado".to_string())?.insert(id.clone(), start.clone());
        let _ = app.emit("game-state", GameState { id: id.clone(), running: true, minutes: 0 });
        let handle = app.clone();
        std::thread::spawn(move || {
            let dur = tracked.wait();
            let minutes = tracker::session_minutes(dur);
            let st = handle.state::<AppState>();
            if let Ok(conn) = st.db.lock() {
                let _ = lib::record_session(&conn, &id, "local", &start, minutes);
            }
            if let Ok(mut r) = st.running.lock() {
                r.remove(&id);
            }
            let _ = handle.emit("game-state", GameState { id, running: false, minutes });
            crate::after_game_ended(&handle);
        });
        return Ok(());
    }
    let (steam, epic) = with_db(&s, |c| Ok((lib::source_external(c, &id, "steam"), lib::source_external(c, &id, "epic"))))?;
    if let Some(appid) = steam {
        return open_store_url(&format!("steam://rungameid/{appid}"));
    }
    if let Some(app_name) = epic {
        return crate::epic::launch_url(&app_name).and_then(|u| open_store_url(&u));
    }
    Err("Este juego no tiene nada que lanzar".into())
}

// ----- Sesiones y logros manuales -----

#[tauri::command(async)]
pub fn add_session(s: State<'_, AppState>, id: String, start: String, minutes: i64) -> Res<()> {
    if !(1..=24 * 60).contains(&minutes) {
        return Err("La duración debe estar entre 1 minuto y 24 horas".into());
    }
    if chrono::DateTime::parse_from_rfc3339(&start).is_err() {
        return Err("Fecha no válida".into());
    }
    with_db(&s, |c| lib::record_session(c, &id, "local", &start, minutes))
}

#[tauri::command(async)]
pub fn set_base_minutes(s: State<'_, AppState>, id: String, minutes: i64) -> Res<()> {
    with_db(&s, |c| lib::set_base_minutes(c, &id, minutes))
}

#[tauri::command(async)]
pub fn suggest_title(exe_path: String) -> Res<String> {
    let exe = scanner::validate_exe(&exe_path)?;
    Ok(scanner::suggest_title(&exe))
}

#[tauri::command(async)]
pub fn delete_session(s: State<'_, AppState>, id: String, start: String) -> Res<()> {
    with_db(&s, |c| lib::delete_session(c, &id, &start))
}

#[tauri::command(async)]
pub fn ach_add(s: State<'_, AppState>, id: String, name: String, description: String) -> Res<String> {
    with_db(&s, |c| lib::add_manual_achievement(c, &id, &name, &description))
}

#[tauri::command(async)]
pub fn ach_set(s: State<'_, AppState>, id: String, ach_id: String, unlocked: bool) -> Res<()> {
    with_db(&s, |c| lib::set_achievement(c, &id, &ach_id, unlocked))
}

#[tauri::command(async)]
pub fn ach_delete(s: State<'_, AppState>, id: String, ach_id: String) -> Res<()> {
    with_db(&s, |c| lib::delete_manual_achievement(c, &id, &ach_id))
}

// ----- Duplicados -----

#[tauri::command(async)]
pub fn duplicates(s: State<'_, AppState>) -> Res<Vec<Vec<String>>> {
    with_db(&s, |c| lib::find_duplicates(c))
}

#[tauri::command(async)]
pub fn merge_games(s: State<'_, AppState>, keep: String, drop: String) -> Res<()> {
    with_db(&s, |c| lib::merge_games(c, &keep, &drop))
}

// ----- Escáner y bandeja de revisión -----

#[tauri::command(async)]
pub fn scan_run(app: AppHandle, s: State<'_, AppState>) -> Res<usize> {
    let downloads = app.path().download_dir().ok();
    let found: Vec<Candidate> = scanner::scan_all(downloads.as_deref());
    with_db(&s, |c| scanner::inbox_add(c, &found).map_err(|e| e.to_string()))
}

#[tauri::command(async)]
pub fn inbox_list(s: State<'_, AppState>) -> Res<Vec<InboxItem>> {
    with_db(&s, |c| scanner::inbox_list(c).map_err(|e| e.to_string()))
}

#[derive(Deserialize)]
pub struct ImportItem {
    pub id: i64,
    pub title: String,
}

/// Importa lo marcado en la bandeja. Devuelve los ids de los juegos creados.
#[tauri::command(async)]
pub fn inbox_import(s: State<'_, AppState>, items: Vec<ImportItem>) -> Res<Vec<String>> {
    with_db(&s, |c| {
        let mut created = Vec::new();
        for it in items {
            let exe: String = c.query_row("SELECT exe_path FROM inbox WHERE id = ?1", [it.id], |r| r.get(0)).map_err(|_| "Elemento no encontrado en la bandeja".to_string())?;
            let exe = scanner::validate_exe(&exe)?;
            match lib::add_local(c, &it.title, &exe.to_string_lossy()) {
                Ok(id) => created.push(id),
                Err(e) if e.contains("ya está") => {}
                Err(e) => return Err(e),
            }
            scanner::inbox_remove(c, &[it.id]).map_err(|e| e.to_string())?;
        }
        Ok(created)
    })
}

#[tauri::command(async)]
pub fn inbox_dismiss(s: State<'_, AppState>, ids: Vec<i64>) -> Res<()> {
    with_db(&s, |c| scanner::inbox_dismiss(c, &ids).map_err(|e| e.to_string()))
}

// ----- Ajustes que necesita el lado Rust -----

const SETTING_KEYS: &[&str] = &["closeToTray", "startMinimized", "syncHours"];
/// La interfaz la lee para enseñar la última sincronización, pero no puede cambiarla.
const READ_ONLY_KEYS: &[&str] = &["last_sync_all"];

#[tauri::command(async)]
pub fn get_settings(s: State<'_, AppState>) -> Res<HashMap<String, String>> {
    with_db(&s, |c| Ok(SETTING_KEYS.iter().chain(READ_ONLY_KEYS).filter_map(|k| db::get_setting(c, k).map(|v| (k.to_string(), v))).collect()))
}

#[tauri::command(async)]
pub fn set_setting(app: AppHandle, s: State<'_, AppState>, key: String, value: String) -> Res<()> {
    if !SETTING_KEYS.contains(&key.as_str()) {
        return Err("ajuste desconocido".into());
    }
    with_db(&s, |c| db::set_setting(c, &key, &value))?;
    if key == "closeToTray" && value == "true" {
        crate::ensure_tray(&app);
    }
    Ok(())
}

// ----- Copias de seguridad -----

#[tauri::command(async)]
pub fn export_backup(app: AppHandle, s: State<'_, AppState>) -> Res<Option<String>> {
    let name = format!("ludoteca-copia-{}.zip", chrono::Local::now().format("%Y%m%d"));
    let Some(dest) = app.dialog().file().set_file_name(name).add_filter("Copia de Ludoteca", &["zip"]).blocking_save_file().and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    with_db(&s, |c| crate::backup::export(c, &s.paths.images, &dest, &s.paths.tmp))?;
    Ok(Some(dest.to_string_lossy().into()))
}

/// Restaura una copia. Antes guarda una copia automática de lo actual.
#[tauri::command(async)]
pub fn import_backup(app: AppHandle, s: State<'_, AppState>) -> Res<Option<String>> {
    let Some(src) = pick(&app, "Copia de Ludoteca", &["zip"]) else { return Ok(None) };
    let work = s.paths.tmp.join("import");
    let _ = std::fs::remove_dir_all(&work);
    let ex = crate::backup::read_archive(&src, &work, &s.paths.images)?;
    with_db(&s, |c| {
        std::fs::create_dir_all(&s.paths.backups).map_err(|e| e.to_string())?;
        let keep = s.paths.backups.join(format!("antes-de-importar-{}.db", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        c.execute_batch(&format!("VACUUM INTO '{}'", keep.to_string_lossy().replace('\'', "''"))).map_err(|e| e.to_string())?;
        crate::backup::restore_into(c, &ex.db)
    })?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(Some(format!("{} imágenes propias restauradas", ex.images)))
}

#[tauri::command(async)]
pub fn stats_activity(s: State<'_, AppState>) -> Res<db::stats::Activity> {
    with_db(&s, |c| db::stats::activity(c, chrono::Utc::now()))
}

#[tauri::command(async)]
pub fn collection_rename(s: State<'_, AppState>, old: String, new: String) -> Res<()> {
    with_db(&s, |c| lib::rename_collection(c, &old, &new))
}

#[tauri::command(async)]
pub fn collection_delete(s: State<'_, AppState>, name: String) -> Res<()> {
    with_db(&s, |c| lib::delete_collection(c, &name))
}
