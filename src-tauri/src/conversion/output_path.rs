use std::path::{Path, PathBuf};

use crate::models::OutputStrategy;

pub fn build_output_path(
    input_path: &Path,
    target_format: &str,
    output_strategy: &OutputStrategy,
    default_directory: Option<&Path>,
    task_directory: Option<&Path>,
) -> Result<PathBuf, String> {
    if target_format.is_empty()
        || target_format.starts_with('.')
        || target_format
            .chars()
            .any(|value| matches!(value, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        || matches!(target_format.chars().last(), Some(' ' | '.'))
    {
        return Err(format!("非法目标格式：{target_format}"));
    }

    let file_stem = input_path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| format!("无法读取文件名：{}", input_path.display()))?;

    let output_dir = match output_strategy {
        OutputStrategy::DefaultDirectory => default_directory
            .ok_or_else(|| "未设置默认输出目录".to_string())?
            .to_path_buf(),
        OutputStrategy::SourceDirectory => input_path
            .parent()
            .ok_or_else(|| format!("无法解析源文件目录：{}", input_path.display()))?
            .to_path_buf(),
        OutputStrategy::TaskDirectory => task_directory
            .ok_or_else(|| "未选择当前任务输出目录".to_string())?
            .to_path_buf(),
    };

    Ok(uniquify_output_path(
        output_dir.join(format!("{file_stem}.{target_format}")),
    ))
}

pub fn uniquify_output_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }

    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("output");
    let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("");

    for index in 1.. {
        let candidate = if extension.is_empty() {
            parent.join(format!("{stem}({index})"))
        } else {
            parent.join(format!("{stem}({index}).{extension}"))
        };

        if !candidate.exists() {
            return candidate;
        }
    }

    unreachable!("递增重名后缀应当总能找到可用文件名")
}

#[cfg(test)]
mod tests {
    use super::{build_output_path, uniquify_output_path};
    use crate::models::OutputStrategy;
    use std::{
        fs,
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn uses_source_directory_strategy() {
        let output = build_output_path(
            Path::new("C:/media/song.wav"),
            "mp3",
            &OutputStrategy::SourceDirectory,
            None,
            None,
        )
        .unwrap();

        assert_eq!(output, Path::new("C:/media/song.mp3"));
    }

    #[test]
    fn uses_default_directory_strategy() {
        let output = build_output_path(
            Path::new("C:/media/song.wav"),
            "mp3",
            &OutputStrategy::DefaultDirectory,
            Some(Path::new("D:/exports")),
            None,
        )
        .unwrap();

        assert_eq!(output, Path::new("D:/exports/song.mp3"));
    }

    #[test]
    fn uses_task_directory_strategy() {
        let output = build_output_path(
            Path::new("C:/media/song.wav"),
            "mp3",
            &OutputStrategy::TaskDirectory,
            None,
            Some(Path::new("D:/tasks/current")),
        )
        .unwrap();

        assert_eq!(output, Path::new("D:/tasks/current/song.mp3"));
    }

    #[test]
    fn rejects_invalid_target_format() {
        for invalid_target_format in ["", ".mp3", "mp/3", "mp\\3"] {
            let result = build_output_path(
                Path::new("C:/media/song.wav"),
                invalid_target_format,
                &OutputStrategy::SourceDirectory,
                None,
                None,
            );

            assert!(
                result.is_err(),
                "expected invalid target format {invalid_target_format:?} to be rejected"
            );
        }
    }

    #[test]
    fn rejects_windows_reserved_characters_in_target_format() {
        for invalid_target_format in ["mp<3", "mp>3", "mp:3", "mp\"3", "mp|3", "mp?3", "mp*3"] {
            let result = build_output_path(
                Path::new("C:/media/song.wav"),
                invalid_target_format,
                &OutputStrategy::SourceDirectory,
                None,
                None,
            );

            assert!(
                result.is_err(),
                "expected Windows-reserved target format {invalid_target_format:?} to be rejected"
            );
        }
    }

    #[test]
    fn rejects_target_format_with_trailing_space_or_dot() {
        for invalid_target_format in ["mp3 ", "mp3."] {
            let result = build_output_path(
                Path::new("C:/media/song.wav"),
                invalid_target_format,
                &OutputStrategy::SourceDirectory,
                None,
                None,
            );

            assert!(
                result.is_err(),
                "expected trailing-invalid target format {invalid_target_format:?} to be rejected"
            );
        }
    }

    #[test]
    fn appends_counter_when_output_exists() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("file-convert-output-path-{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        let original = dir.join("demo.mp4");
        fs::write(&original, b"occupied").unwrap();

        let unique = uniquify_output_path(original.clone());

        assert_eq!(unique, dir.join("demo(1).mp4"));
        let _ = fs::remove_dir_all(&dir);
    }
}
