mod backup;
mod catalog;
mod cmd_catalog;
mod cmd_epic;
mod cmd_hub;
mod cmd_media;
mod cmd_steam;
mod commands;
mod db;
mod epic;
mod hub;
mod igdb;
mod imgcache;
mod images;
mod naming;
mod net;
mod preload;
mod scanner;
mod secrets;
mod sgdb;
mod steam;
mod tracker;
mod updates;
mod vdf;

use commands::{AppState, Paths};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri_plugin_window_state::StateFlags;
use tauri::{AppHandle, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};

const TRAY_ID: &str = "ludoteca-tray";
/// La ventana se destruyó a propósito (bandeja o juego en marcha): la app sigue viva sin interfaz.
static HEADLESS: AtomicBool = AtomicBool::new(false);

fn setting(app: &AppHandle, key: &str) -> bool {
    let st = app.state::<AppState>();
    st.db.lock().ok().and_then(|c| db::get_setting(&c, key)).map(|v| v == "true").unwrap_or(false)
}

fn games_running(app: &AppHandle) -> bool {
    app.state::<AppState>().running.lock().map(|r| !r.is_empty()).unwrap_or(false)
}

pub(crate) fn open_main_window(app: &AppHandle) {
    HEADLESS.store(false, Ordering::SeqCst);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    if let Some(cfg) = app.config().app.windows.first()
        && let Ok(builder) = WebviewWindowBuilder::from_config(app, cfg)
        && let Ok(w) = builder.build()
    {
        let _ = w.set_focus();
    }
}

pub(crate) fn ensure_tray(app: &AppHandle) {
    if app.tray_by_id(TRAY_ID).is_some() {
        return;
    }
    let Ok(open) = MenuItem::with_id(app, "open", "Abrir Ludoteca", true, None::<&str>) else { return };
    let Ok(quit) = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>) else { return };
    let Ok(menu) = Menu::with_items(app, &[&open, &quit]) else { return };
    let mut b = TrayIconBuilder::with_id(TRAY_ID).tooltip("Ludoteca").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    let _ = b
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => open_main_window(app),
            "quit" => {
                HEADLESS.store(false, Ordering::SeqCst);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                open_main_window(tray.app_handle());
            }
        })
        .build(app);
}

/// Cuando termina un juego y la app solo seguía viva por él, se cierra (sin interfaz no hay nada que hacer).
pub(crate) fn after_game_ended(app: &AppHandle) {
    if HEADLESS.load(Ordering::SeqCst) && !games_running(app) && !setting(app, "closeToTray") {
        app.exit(0);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Sin DECORATIONS: una ventana guardada con bordes de Windows duplicaría la barra de título propia.
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(StateFlags::all() - StateFlags::DECORATIONS).build())
        .manage(updates::UpdateState::default())
        .setup(|app| {
            // LUDOTECA_DATA_DIR permite probar sin tocar los datos reales.
            let data = std::env::var_os("LUDOTECA_DATA_DIR").map(std::path::PathBuf::from).unwrap_or(app.path().app_data_dir()?);
            let paths = Paths::new(data);
            std::fs::create_dir_all(&paths.images)?;
            // Solo las imágenes de la app se pueden servir al WebView.
            app.asset_protocol_scope().allow_directory(&paths.images, true)?;
            let cache = paths.data.join("imgcache");
            std::fs::create_dir_all(&cache)?;
            app.asset_protocol_scope().allow_directory(&cache, true)?;
            let mut conn = db::open(&paths.db, &paths.backups).map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            // Solo para medir rendimiento con una carpeta de pruebas (LUDOTECA_DATA_DIR): nunca con los datos reales.
            if let (Some(n), true) = (std::env::var("LUDOTECA_SEED").ok().and_then(|v| v.parse::<usize>().ok()), std::env::var_os("LUDOTECA_DATA_DIR").is_some()) {
                let _ = db::seed::seed_demo(&mut conn, n);
            }
            let _ = net::prune_log(&conn);
            let net = net::Net::new(&paths.db)?;
            app.manage(AppState { db: Mutex::new(conn), paths, running: Mutex::new(HashMap::new()), net, igdb: Default::default(), failed_images: Default::default() });
            let handle = app.handle().clone();
            if setting(&handle, "closeToTray") || setting(&handle, "startMinimized") {
                ensure_tray(&handle);
            }
            if setting(&handle, "startMinimized") {
                // Arranque minimizado: sin ventana (y sin WebView2) hasta que se abra desde la bandeja.
                ensure_tray(&handle);
                HEADLESS.store(true, Ordering::SeqCst);
            } else {
                open_main_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                let app = window.app_handle();
                let tray = setting(app, "closeToTray");
                if tray || games_running(app) {
                    // Se destruye la ventana para liberar la memoria del WebView; la app sigue en la bandeja.
                    api.prevent_close();
                    ensure_tray(app);
                    HEADLESS.store(true, Ordering::SeqCst);
                    let _ = window.destroy();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            updates::check_for_updates,
            updates::install_update,
            commands::app_info,
            commands::library,
            commands::game_detail,
            cmd_catalog::catalog_search,
            cmd_catalog::catalog_info,
            cmd_catalog::catalog_add,
            commands::delete_game,
            commands::save_edit,
            commands::pick_exe,
            commands::set_game_image,
            commands::clear_game_image,
            commands::running_games,
            commands::launch_game,
            commands::add_session,
            commands::delete_session,
            commands::set_base_minutes,
            commands::suggest_title,
            commands::ach_add,
            commands::ach_set,
            commands::ach_delete,
            commands::duplicates,
            commands::merge_games,
            commands::scan_run,
            commands::inbox_list,
            commands::inbox_import,
            commands::inbox_dismiss,
            commands::get_settings,
            commands::set_setting,
            commands::export_backup,
            commands::import_backup,
            commands::stats_activity,
            commands::collection_rename,
            commands::collection_delete,
            cmd_hub::game_friends,
            cmd_hub::friend_counts,
            cmd_hub::steam_profile,
            cmd_hub::steam_local,
            preload::preload_status,
            preload::preload,
            cmd_epic::epic_status,
            cmd_epic::epic_set_enabled,
            cmd_epic::epic_install,
            cmd_epic::epic_open_login,
            cmd_epic::epic_login,
            cmd_epic::epic_logout,
            cmd_epic::epic_sync,
            cmd_epic::epic_refresh_game,
            cmd_media::image_get,
            cmd_media::image_cache_stats,
            cmd_media::image_cache_clear,
            cmd_media::image_cache_budget,
            cmd_media::media_status,
            cmd_media::sgdb_set_key,
            cmd_media::sgdb_clear_key,
            cmd_media::igdb_set,
            cmd_media::igdb_clear,
            cmd_media::image_options,
            cmd_media::image_choose,
            cmd_media::image_unchoose,
            cmd_media::igdb_search,
            cmd_media::sync_all,
            cmd_media::net_log,
            cmd_steam::steam_status,
            cmd_steam::steam_set_key,
            cmd_steam::steam_clear_key,
            cmd_steam::steam_login,
            cmd_steam::steam_logout,
            cmd_steam::steam_sync,
            cmd_steam::steam_refresh_game,
            cmd_steam::steam_applist_sync,
            cmd_steam::steam_associate,
            cmd_steam::steam_auto_match,
            cmd_steam::steam_image_options,
            cmd_steam::steam_screenshots,
            cmd_steam::install_game,
        ])
        .build(tauri::generate_context!())
        .expect("error al construir la aplicación");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { code, api, .. } = &event {
            // Cerrar la última ventana no cierra la app si está en bandeja o hay un juego rastreándose.
            if code.is_none() && HEADLESS.load(Ordering::SeqCst) {
                api.prevent_exit();
                return;
            }
        }
        // Si hay una actualización descargada y el usuario cierra la app, se instala
        // sin reabrirla (en Windows el instalador sale del proceso).
        if let RunEvent::ExitRequested { .. } = event
            && updates::has_pending(handle)
        {
            let _ = tauri::async_runtime::block_on(updates::install(handle, false));
        }
    });
}
