use tauri::{AppHandle, Window};

use crate::{
    conversion,
    models::{AppSettings, ConvertRequest, ConvertSummary},
    settings,
};

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<AppSettings, String> {
    settings::load_settings(&app)
}

#[tauri::command]
pub fn update_default_output_dir(app: AppHandle, path: Option<String>) -> Result<AppSettings, String> {
    let mut settings = settings::load_settings(&app)?;
    settings.default_output_dir = path;
    settings::save_settings(&app, &settings)
}

#[tauri::command]
pub fn run_conversion(
    app: AppHandle,
    window: Window,
    request: ConvertRequest,
) -> Result<ConvertSummary, String> {
    conversion::service::run_conversion(app, window, request)
}

#[cfg(test)]
mod tests {
    #[test]
    fn update_default_output_dir_reads_existing_settings_before_saving() {
        let source = include_str!("commands.rs");
        let implementation = source.split("#[cfg(test)]").next().unwrap();

        assert!(
            implementation.contains("let mut settings = settings::load_settings(&app)?;")
                && implementation.contains("settings.default_output_dir = path;"),
            "update_default_output_dir 应先读取现有设置并只更新 default_output_dir"
        );
    }
}
