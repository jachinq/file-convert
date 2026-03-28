use std::{
    path::{Path, PathBuf},
    process::Command,
};

use tauri::{AppHandle, Manager};

pub fn ffmpeg_binary_path(app: &AppHandle) -> Result<PathBuf, String> {
    let resource_dir = app.path().resource_dir().map_err(|err| err.to_string())?;
    let binary = resource_dir.join("ffmpeg.exe");

    if !binary.exists() {
        return Err(format!("未找到内置 ffmpeg：{}", binary.display()));
    }

    Ok(binary)
}

pub fn build_ffmpeg_args(input: &Path, output: &Path) -> Vec<String> {
    vec![
        "-y".to_string(),
        "-i".to_string(),
        input.display().to_string(),
        output.display().to_string(),
    ]
}

pub fn run_ffmpeg(app: &AppHandle, input: &Path, output: &Path) -> Result<(), String> {
    let binary = ffmpeg_binary_path(app)?;
    let status = Command::new(binary)
        .args(build_ffmpeg_args(input, output))
        .status()
        .map_err(|err| err.to_string())?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("ffmpeg 执行失败，退出码：{:?}", status.code()))
    }
}

#[cfg(test)]
mod tests {
    use super::build_ffmpeg_args;
    use std::path::Path;

    #[test]
    fn builds_basic_ffmpeg_args() {
        let args = build_ffmpeg_args(Path::new("C:/in/song.wav"), Path::new("D:/out/song.mp3"));

        assert_eq!(
            args,
            vec![
                "-y".to_string(),
                "-i".to_string(),
                "C:/in/song.wav".to_string(),
                "D:/out/song.mp3".to_string(),
            ]
        );
    }
}
