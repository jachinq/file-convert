use std::path::{Path, PathBuf};

use crate::models::FileKind;

pub fn detect_file_kind(path: &Path) -> Option<FileKind> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())?;

    match extension.as_str() {
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" => Some(FileKind::Audio),
        "mp4" | "mkv" | "mov" | "avi" | "webm" => Some(FileKind::Video),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => Some(FileKind::Image),
        _ => None,
    }
}

pub fn ensure_uniform_kind(paths: &[PathBuf]) -> Result<FileKind, String> {
    let mut current_kind: Option<FileKind> = None;

    for path in paths {
        let kind = detect_file_kind(path)
            .ok_or_else(|| format!("不支持的文件类型：{}", path.display()))?;

        match current_kind {
            None => current_kind = Some(kind),
            Some(existing) if existing == kind => {}
            Some(_) => return Err("当前任务仅支持同类型文件".to_string()),
        }
    }

    current_kind.ok_or_else(|| "请至少选择一个文件".to_string())
}

#[cfg(test)]
mod tests {
    use super::{detect_file_kind, ensure_uniform_kind};
    use crate::models::FileKind;
    use std::path::{Path, PathBuf};

    #[test]
    fn detects_supported_extensions() {
        assert_eq!(detect_file_kind(Path::new("clip.mp4")), Some(FileKind::Video));
        assert_eq!(detect_file_kind(Path::new("song.mp3")), Some(FileKind::Audio));
        assert_eq!(detect_file_kind(Path::new("poster.png")), Some(FileKind::Image));
    }

    #[test]
    fn detects_extensions_case_insensitively() {
        assert_eq!(detect_file_kind(Path::new("clip.MP4")), Some(FileKind::Video));
        assert_eq!(detect_file_kind(Path::new("photo.JPEG")), Some(FileKind::Image));
    }

    #[test]
    fn rejects_mixed_file_kinds() {
        let error = ensure_uniform_kind(&[
            PathBuf::from("C:/media/clip.mp4"),
            PathBuf::from("C:/media/poster.png"),
        ])
        .unwrap_err();

        assert!(error.contains("同类型"));
    }

    #[test]
    fn rejects_empty_inputs() {
        let error = ensure_uniform_kind(&[]).unwrap_err();

        assert_eq!(error, "请至少选择一个文件");
    }
}
