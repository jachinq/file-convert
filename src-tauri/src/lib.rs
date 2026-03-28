mod commands;
mod conversion;
mod models;
mod settings;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_default_output_dir,
            commands::run_conversion
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
