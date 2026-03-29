#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};

use tauri::{AppHandle, Manager};

use crate::models::FileKind;

#[cfg(target_os = "windows")]
use winapi::um::winbase::CREATE_NO_WINDOW;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VideoEncoderBackend {
    Cpu,
    NvidiaNvenc,
    NvidiaAv1Nvenc,
    IntelQsv,
    AmdAmf,
}

static CACHED_GPU_BACKENDS: OnceLock<Mutex<BTreeMap<String, Option<VideoEncoderBackend>>>> =
    OnceLock::new();

impl VideoEncoderBackend {
    fn gpu_encoder_name(self) -> Option<&'static str> {
        match self {
            Self::Cpu => None,
            Self::NvidiaNvenc => Some("h264_nvenc"),
            Self::NvidiaAv1Nvenc => Some("av1_nvenc"),
            Self::IntelQsv => Some("h264_qsv"),
            Self::AmdAmf => Some("h264_amf"),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::NvidiaNvenc => "NVIDIA NVENC",
            Self::NvidiaAv1Nvenc => "NVIDIA AV1 NVENC",
            Self::IntelQsv => "Intel QSV",
            Self::AmdAmf => "AMD AMF",
        }
    }
}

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

fn target_format_allows_gpu_preference(target_format: &str) -> bool {
    let target_format = target_format.trim().to_ascii_lowercase();
    println!("target_format: {}", target_format);
    matches!(target_format.as_str(), "mp4" | "mkv" | "webm")
}

fn select_preferred_gpu_backend(
    target_format: &str,
    encoders_output: &str,
) -> Option<VideoEncoderBackend> {
    let target_format = target_format.trim().to_ascii_lowercase();
    let encoders_output = encoders_output.to_ascii_lowercase();

    match target_format.as_str() {
        "webm" => {
            if encoders_output.contains("av1_nvenc") {
                Some(VideoEncoderBackend::NvidiaAv1Nvenc)
            } else {
                None
            }
        }
        "mp4" | "mkv" => {
            if encoders_output.contains("h264_nvenc") {
                Some(VideoEncoderBackend::NvidiaNvenc)
            } else if encoders_output.contains("h264_qsv") {
                Some(VideoEncoderBackend::IntelQsv)
            } else if encoders_output.contains("h264_amf") {
                Some(VideoEncoderBackend::AmdAmf)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn build_gpu_ffmpeg_args(
    input: &Path,
    output: &Path,
    backend: VideoEncoderBackend,
) -> Vec<String> {
    let Some(encoder) = backend.gpu_encoder_name() else {
        return build_ffmpeg_args(input, output);
    };

    vec![
        "-y".to_string(),
        "-i".to_string(),
        input.display().to_string(),
        "-c:v".to_string(),
        encoder.to_string(),
        output.display().to_string(),
    ]
}

fn build_ffmpeg_args_for_backend(
    input: &Path,
    output: &Path,
    backend: VideoEncoderBackend,
) -> Vec<String> {
    match backend {
        VideoEncoderBackend::Cpu => build_ffmpeg_args(input, output),
        _ => build_gpu_ffmpeg_args(input, output, backend),
    }
}

fn create_ffmpeg_command(binary: &Path) -> Command {
    let mut cmd = Command::new(binary);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd
}

fn execute_ffmpeg(binary: &Path, args: &[String]) -> Result<(), String> {
    println!("args: {}", args.join(" "));

    // if true {
    //     return Ok(()); // todo: remove this line when ffmpeg is fixed
    // }

    let status = create_ffmpeg_command(binary)
        .args(args)
        .status()
        .map_err(|err| err.to_string())?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("ffmpeg 执行失败，退出码：{:?}", status.code()))
    }
}

fn detect_preferred_gpu_backend(
    binary: &Path,
    target_format: &str,
) -> Option<VideoEncoderBackend> {
    let output = create_ffmpeg_command(binary)
        .args(["-hide_banner", "-encoders"])
        .output()
        .ok()?;

    if !output.status.success() {
        println!("check ffmpeg encoders failed: {:?}", output.status.code());
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let encoders_output = format!("{stdout}\n{stderr}");

    println!("ffmpeg encoders output:\n{}", encoders_output);
    select_preferred_gpu_backend(target_format, &encoders_output)
}

fn cached_gpu_backends() -> &'static Mutex<BTreeMap<String, Option<VideoEncoderBackend>>> {
    CACHED_GPU_BACKENDS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn get_cached_preferred_gpu_backend(
    binary: &Path,
    target_format: &str,
) -> Option<VideoEncoderBackend> {
    let cache_key = target_format.trim().to_ascii_lowercase();

    if let Some(cached_backend) = cached_gpu_backends()
        .lock()
        .expect("gpu backend cache poisoned")
        .get(&cache_key)
        .copied()
    {
        if let Some(backend) = cached_backend {
            println!("use cached gpu backend for {}: {}", cache_key, backend.label());
        } else {
            println!("use cached gpu backend for {}: CPU fallback", cache_key);
        }

        return cached_backend;
    }

    println!("start detecting preferred gpu backend for {}", cache_key);
    let detected_backend = detect_preferred_gpu_backend(binary, &cache_key);

    match detected_backend {
        Some(backend) => println!("cache gpu backend for {}: {}", cache_key, backend.label()),
        None => println!("cache gpu backend for {}: CPU fallback", cache_key),
    }

    cached_gpu_backends()
        .lock()
        .expect("gpu backend cache poisoned")
        .insert(cache_key, detected_backend);

    detected_backend
}

pub fn run_ffmpeg(
    app: &AppHandle,
    input: &Path,
    output: &Path,
    kind: FileKind,
    target_format: &str,
) -> Result<(), String> {
    let binary = ffmpeg_binary_path(app)?;
    let cpu_args = build_ffmpeg_args_for_backend(input, output, VideoEncoderBackend::Cpu);

    if kind != FileKind::Video || !target_format_allows_gpu_preference(target_format) {
        println!("use cpu backend for {:?}", kind);
        return execute_ffmpeg(&binary, &cpu_args);
    }

    let Some(gpu_backend) = get_cached_preferred_gpu_backend(&binary, target_format) else {
        println!("detecting preferred gpu backend failed, fallback to cpu backend for {:?}", kind);
        return execute_ffmpeg(&binary, &cpu_args);
    };

    let gpu_args = build_gpu_ffmpeg_args(input, output, gpu_backend);
    println!("use gpu backend: {}", gpu_backend.label());

    match execute_ffmpeg(&binary, &gpu_args) {
        Ok(()) => Ok(()),
        Err(gpu_error) => match execute_ffmpeg(&binary, &cpu_args) {
            Ok(()) => Ok(()),
            Err(cpu_error) => Err(format!(
                "ffmpeg 转码失败。GPU 尝试（{}）失败：{}；CPU 回退失败：{}",
                gpu_backend.label(),
                gpu_error,
                cpu_error,
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        VideoEncoderBackend, build_ffmpeg_args, build_ffmpeg_args_for_backend,
        build_gpu_ffmpeg_args, cached_gpu_backends, get_cached_preferred_gpu_backend,
        select_preferred_gpu_backend, target_format_allows_gpu_preference,
    };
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

    #[test]
    fn allows_gpu_for_mp4_mkv_and_webm() {
        assert!(target_format_allows_gpu_preference("mp4"));
        assert!(target_format_allows_gpu_preference("MKV"));
        assert!(target_format_allows_gpu_preference("webm"));
        assert!(!target_format_allows_gpu_preference("mp3"));
    }

    #[test]
    fn prefers_h264_encoders_for_mp4_and_mkv() {
        let encoders_output = "h264_qsv\nh264_nvenc\nh264_amf\nav1_nvenc";

        assert_eq!(
            select_preferred_gpu_backend("mp4", encoders_output),
            Some(VideoEncoderBackend::NvidiaNvenc)
        );
        assert_eq!(
            select_preferred_gpu_backend("mkv", encoders_output),
            Some(VideoEncoderBackend::NvidiaNvenc)
        );
    }

    #[test]
    fn prefers_av1_nvenc_for_webm() {
        let encoders_output = "h264_nvenc\nav1_nvenc\nh264_qsv";

        assert_eq!(
            select_preferred_gpu_backend("webm", encoders_output),
            Some(VideoEncoderBackend::NvidiaAv1Nvenc)
        );
    }

    #[test]
    fn falls_back_to_qsv_then_amf_when_higher_priority_encoders_are_missing() {
        assert_eq!(
            select_preferred_gpu_backend("mp4", "h264_qsv\nh264_amf"),
            Some(VideoEncoderBackend::IntelQsv)
        );
        assert_eq!(
            select_preferred_gpu_backend("mp4", "h264_amf"),
            Some(VideoEncoderBackend::AmdAmf)
        );
        assert_eq!(select_preferred_gpu_backend("mp4", "libx264"), None);
    }

    #[test]
    fn returns_none_for_webm_when_av1_nvenc_is_missing() {
        assert_eq!(
            select_preferred_gpu_backend("webm", "h264_nvenc\nh264_qsv\nh264_amf"),
            None
        );
    }

    #[test]
    fn builds_gpu_ffmpeg_args_with_explicit_video_encoder() {
        let args = build_gpu_ffmpeg_args(
            Path::new("C:/in/clip.mov"),
            Path::new("D:/out/clip.mp4"),
            VideoEncoderBackend::NvidiaNvenc,
        );

        assert_eq!(
            args,
            vec![
                "-y".to_string(),
                "-i".to_string(),
                "C:/in/clip.mov".to_string(),
                "-c:v".to_string(),
                "h264_nvenc".to_string(),
                "D:/out/clip.mp4".to_string(),
            ]
        );
    }

    #[test]
    fn builds_webm_gpu_ffmpeg_args_with_av1_nvenc() {
        let args = build_gpu_ffmpeg_args(
            Path::new("C:/in/clip.mov"),
            Path::new("D:/out/clip.webm"),
            VideoEncoderBackend::NvidiaAv1Nvenc,
        );

        assert_eq!(
            args,
            vec![
                "-y".to_string(),
                "-i".to_string(),
                "C:/in/clip.mov".to_string(),
                "-c:v".to_string(),
                "av1_nvenc".to_string(),
                "D:/out/clip.webm".to_string(),
            ]
        );
    }

    #[test]
    fn cpu_backend_keeps_default_args_shape() {
        let args = build_ffmpeg_args_for_backend(
            Path::new("C:/in/clip.mov"),
            Path::new("D:/out/clip.mp4"),
            VideoEncoderBackend::Cpu,
        );

        assert_eq!(
            args,
            build_ffmpeg_args(Path::new("C:/in/clip.mov"), Path::new("D:/out/clip.mp4"))
        );
    }

    #[test]
    fn cache_is_scoped_by_target_format() {
        let mut cache = cached_gpu_backends()
            .lock()
            .expect("gpu backend cache poisoned");
        cache.clear();
        cache.insert("mp4".to_string(), Some(VideoEncoderBackend::IntelQsv));
        cache.insert("webm".to_string(), Some(VideoEncoderBackend::NvidiaAv1Nvenc));
        drop(cache);

        assert_eq!(
            get_cached_preferred_gpu_backend(Path::new("C:/ffmpeg.exe"), "mp4"),
            Some(VideoEncoderBackend::IntelQsv)
        );
        assert_eq!(
            get_cached_preferred_gpu_backend(Path::new("C:/ffmpeg.exe"), "webm"),
            Some(VideoEncoderBackend::NvidiaAv1Nvenc)
        );
    }
}

