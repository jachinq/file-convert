use std::{collections::BTreeSet, path::PathBuf};

use tauri::{AppHandle, Emitter, Window};

use crate::{
    models::{
        AppSettings, ConvertRequest, ConvertSummary, FileKind, FileStatus, FileStatusEvent,
    },
    settings,
};

use super::{ffmpeg, file_type, output_path};

pub const FILE_STATUS_EVENT: &str = "conversion://file-status";
pub const TASK_SUMMARY_EVENT: &str = "conversion://task-summary";

#[derive(Debug, Clone)]
pub struct PreparedJob {
    pub id: String,
    pub input_path: PathBuf,
    pub output_path: Option<PathBuf>,
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PreparedTask {
    pub _kind: FileKind,
    pub jobs: Vec<PreparedJob>,
}

fn normalize_optional_directory(path: Option<&String>) -> Option<PathBuf> {
    path.and_then(|value| {
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
    })
}

pub fn prepare_jobs(request: &ConvertRequest, settings: &AppSettings) -> Result<PreparedTask, String> {
    if request.input_paths.is_empty() {
        return Err("请至少选择一个文件".to_string());
    }

    let input_paths: Vec<PathBuf> = request.input_paths.iter().map(PathBuf::from).collect();
    let kind = file_type::ensure_uniform_kind(&input_paths)?;

    let allowed_formats = match kind {
        FileKind::Audio => ["mp3", "wav", "flac"].as_slice(),
        FileKind::Video => ["mp4", "mkv", "webm"].as_slice(),
        FileKind::Image => ["png", "jpg", "webp"].as_slice(),
    };

    if !allowed_formats.contains(&request.target_format.as_str()) {
        return Err("目标格式与当前文件类型不匹配".to_string());
    }

    let default_directory = normalize_optional_directory(settings.default_output_dir.as_ref());
    let task_directory = normalize_optional_directory(request.task_directory.as_ref());

    let jobs = input_paths
        .into_iter()
        .map(|input_path| {
            let id = input_path.display().to_string().replace('\\', "/");
            let input_extension = input_path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();

            if input_extension == request.target_format {
                return Ok(PreparedJob {
                    id,
                    input_path,
                    output_path: None,
                    skip_reason: Some("已是目标格式".to_string()),
                });
            }

            let output_path = output_path::build_output_path(
                &input_path,
                &request.target_format,
                &request.output_strategy,
                default_directory.as_deref(),
                task_directory.as_deref(),
            )?;

            Ok(PreparedJob {
                id,
                input_path,
                output_path: Some(output_path),
                skip_reason: None,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(PreparedTask { _kind: kind, jobs })
}

pub fn run_conversion(
    app: AppHandle,
    window: Window,
    request: ConvertRequest,
) -> Result<ConvertSummary, String> {
    let settings = settings::load_settings(&app)?;
    let prepared = prepare_jobs(&request, &settings)?;
    let total = prepared.jobs.len();

    let mut success = 0;
    let mut failed = 0;
    let mut skipped = 0;
    let mut completed = 0;
    let mut output_directories = BTreeSet::new();

    for job in prepared.jobs {
        if let Some(reason) = job.skip_reason {
            skipped += 1;
            completed += 1;
            window
                .emit(
                    FILE_STATUS_EVENT,
                    FileStatusEvent {
                        id: job.id,
                        status: FileStatus::Skipped,
                        message: Some(reason),
                        output_path: None,
                        completed,
                        total,
                    },
                )
                .map_err(|err| err.to_string())?;
            continue;
        }

        let output_path = job.output_path.clone().expect("output path must exist");
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
            output_directories.insert(parent.display().to_string());
        }

        window
            .emit(
                FILE_STATUS_EVENT,
                FileStatusEvent {
                    id: job.id.clone(),
                    status: FileStatus::Running,
                    message: None,
                    output_path: None,
                    completed,
                    total,
                },
            )
            .map_err(|err| err.to_string())?;

        match ffmpeg::run_ffmpeg(&app, &job.input_path, &output_path) {
            Ok(()) => {
                success += 1;
                completed += 1;
                window
                    .emit(
                        FILE_STATUS_EVENT,
                        FileStatusEvent {
                            id: job.id,
                            status: FileStatus::Success,
                            message: None,
                            output_path: Some(output_path.display().to_string()),
                            completed,
                            total,
                        },
                    )
                    .map_err(|err| err.to_string())?;
            }
            Err(error) => {
                failed += 1;
                completed += 1;
                window
                    .emit(
                        FILE_STATUS_EVENT,
                        FileStatusEvent {
                            id: job.id,
                            status: FileStatus::Failed,
                            message: Some(error),
                            output_path: None,
                            completed,
                            total,
                        },
                    )
                    .map_err(|err| err.to_string())?;
            }
        }
    }

    let summary = ConvertSummary {
        total,
        success,
        failed,
        skipped,
        output_directories: output_directories.into_iter().collect(),
    };

    window
        .emit(TASK_SUMMARY_EVENT, summary.clone())
        .map_err(|err| err.to_string())?;

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::prepare_jobs;
    use crate::models::{AppSettings, ConvertRequest, OutputStrategy};

    #[test]
    fn returns_error_when_input_is_empty() {
        let request = ConvertRequest {
            input_paths: vec![],
            target_format: "mp3".to_string(),
            output_strategy: OutputStrategy::SourceDirectory,
            task_directory: None,
        };

        let error = prepare_jobs(&request, &AppSettings::default()).unwrap_err();

        assert_eq!(error, "请至少选择一个文件");
    }

    #[test]
    fn returns_error_when_target_format_does_not_match_file_kind() {
        let request = ConvertRequest {
            input_paths: vec!["C:/media/song.mp3".to_string()],
            target_format: "mp4".to_string(),
            output_strategy: OutputStrategy::SourceDirectory,
            task_directory: None,
        };

        let error = prepare_jobs(&request, &AppSettings::default()).unwrap_err();

        assert_eq!(error, "目标格式与当前文件类型不匹配");
    }

    #[test]
    fn skips_items_already_in_target_format() {
        let request = ConvertRequest {
            input_paths: vec!["C:/media/song.mp3".to_string()],
            target_format: "mp3".to_string(),
            output_strategy: OutputStrategy::SourceDirectory,
            task_directory: None,
        };

        let prepared = prepare_jobs(&request, &AppSettings::default()).unwrap();

        assert_eq!(prepared.jobs[0].skip_reason.as_deref(), Some("已是目标格式"));
    }

    #[test]
    fn returns_error_when_task_directory_is_blank_for_task_directory_strategy() {
        let request = ConvertRequest {
            input_paths: vec!["C:/media/song.wav".to_string()],
            target_format: "mp3".to_string(),
            output_strategy: OutputStrategy::TaskDirectory,
            task_directory: Some("   ".to_string()),
        };

        let error = prepare_jobs(&request, &AppSettings::default()).unwrap_err();

        assert_eq!(error, "未选择当前任务输出目录");
    }

    #[test]
    fn returns_error_when_default_directory_is_blank_for_default_directory_strategy() {
        let request = ConvertRequest {
            input_paths: vec!["C:/media/song.wav".to_string()],
            target_format: "mp3".to_string(),
            output_strategy: OutputStrategy::DefaultDirectory,
            task_directory: None,
        };
        let settings = AppSettings {
            default_output_dir: Some("   ".to_string()),
        };

        let error = prepare_jobs(&request, &settings).unwrap_err();

        assert_eq!(error, "未设置默认输出目录");
    }
}
