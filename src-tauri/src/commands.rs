use tauri::{AppHandle, Window};

use crate::{
    conversion,
    models::{AppSettings, ConvertRequest, ConvertSummary},
    settings,
};

fn normalize_optional_directory(path: Option<String>) -> Option<String> {
    path.and_then(|value| {
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    })
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<AppSettings, String> {
    settings::load_settings(&app)
}

#[tauri::command]
pub fn update_default_output_dir(app: AppHandle, path: Option<String>) -> Result<AppSettings, String> {
    let mut settings = settings::load_settings(&app)?;
    settings.default_output_dir = normalize_optional_directory(path);
    settings::save_settings(&app, &settings)
}

#[tauri::command]
pub async fn run_conversion(
    app: AppHandle,
    window: Window,
    request: ConvertRequest,
) -> Result<ConvertSummary, String> {
    tauri::async_runtime::spawn_blocking(move || conversion::service::run_conversion(app, window, request))
        .await
        .map_err(|err| err.to_string())?
}

#[cfg(test)]
mod tests {
    use super::normalize_optional_directory;

    #[test]
    fn converts_blank_directory_to_none() {
        assert_eq!(normalize_optional_directory(Some("   ".to_string())), None);
    }

    #[test]
    fn trims_non_blank_directory() {
        assert_eq!(
            normalize_optional_directory(Some("  D:/exports  ".to_string())),
            Some("D:/exports".to_string())
        );
    }
}
