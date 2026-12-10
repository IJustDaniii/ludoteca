mod updates;

use tauri::RunEvent;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(updates::UpdateState::default())
        .invoke_handler(tauri::generate_handler![
            updates::check_for_updates,
            updates::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("error al construir la aplicación");

    app.run(|handle, event| {
        // Si hay una actualización descargada y el usuario cierra la app, se instala
        // sin reabrirla (en Windows el instalador sale del proceso).
        if let RunEvent::ExitRequested { .. } = event {
            if updates::has_pending(handle) {
                let _ = tauri::async_runtime::block_on(updates::install(handle, false));
            }
        }
    });
}
