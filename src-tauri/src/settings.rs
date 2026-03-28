use std::{
    fs,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager};

use crate::models::AppSettings;

pub fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let config_dir = app.path().app_config_dir().map_err(|err| err.to_string())?;
    fs::create_dir_all(&config_dir).map_err(|err| err.to_string())?;
    Ok(config_dir.join("settings.json"))
}

pub fn load_settings_from_path(path: &Path) -> Result<AppSettings, String> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }

    let content = fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(&content).map_err(|err| err.to_string())
}

pub fn save_settings_to_path(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }

    let content = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    fs::write(path, content).map_err(|err| err.to_string())
}

pub fn load_settings(app: &AppHandle) -> Result<AppSettings, String> {
    let path = settings_file_path(app)?;
    load_settings_from_path(&path)
}

pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<AppSettings, String> {
    let path = settings_file_path(app)?;
    save_settings_to_path(&path, settings)?;
    Ok(settings.clone())
}

#[cfg(test)]
mod tests {
    use super::{load_settings_from_path, save_settings_to_path};
    use crate::models::AppSettings;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn returns_default_settings_when_file_is_missing() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("file-convert-missing-settings-{stamp}.json"));
        let _ = std::fs::remove_file(&path);

        let loaded = load_settings_from_path(&path).unwrap();

        assert_eq!(loaded, AppSettings::default());
    }

    #[test]
    fn round_trips_settings_file() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("file-convert-settings-{stamp}.json"));
        let settings = AppSettings {
            default_output_dir: Some("D:/converted".to_string()),
        };

        save_settings_to_path(&path, &settings).unwrap();
        let loaded = load_settings_from_path(&path).unwrap();

        assert_eq!(loaded, settings);
        let _ = std::fs::remove_file(path);
    }
}
