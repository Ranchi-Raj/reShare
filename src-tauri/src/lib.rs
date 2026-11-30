mod transfer;

use tauri::Manager;
use transfer::TransferService;

// Configures and runs the reShare desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let downloads = app
                .path()
                .download_dir()
                .or_else(|_| app.path().home_dir().map(|home| home.join("Downloads")))?;
            let preference = app.path().app_config_dir()?.join("save-location.json");
            let service = TransferService::new(downloads.join("reShare"), preference);
            let _ = service.start(None);
            app.manage(service);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            transfer::dashboard,
            transfer::start_sharing,
            transfer::refresh_invite,
            transfer::decide_pairing,
            transfer::disconnect_device,
            transfer::send_files,
            transfer::choose_folder,
            transfer::open_folder,
            transfer::control_transfer
        ])
        .build(tauri::generate_context!())
        .expect("error while building reShare")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<TransferService>().stop();
            }
        });
}
