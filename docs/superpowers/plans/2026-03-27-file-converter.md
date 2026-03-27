# 文件转换器 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 构建一个仅支持 Windows 的 Tauri 文件转换器，支持点击选文件、拖拽导入、同类型批量转换、三种输出目录策略，以及内置 ffmpeg sidecar。

**Architecture:** 前端保留单窗口单任务模型，用 Vue 3 负责文件收集、任务状态和进度展示；所有格式校验、输出路径计算、设置持久化和 ffmpeg 进程执行都集中在 Rust 后端。Tauri 通过 `bundle.externalBin` 打包 `ffmpeg.exe`，运行时统一从 `app.path().resource_dir()` 解析二进制路径。

**Tech Stack:** Tauri 2、Vue 3、TypeScript、Vitest、Rust、serde、ffmpeg sidecar

---

> 当前目录还不是 Git 仓库，所以每个任务里的 `git commit` 都是推荐命令。若要保留提交历史，请先在项目根目录执行 `git init`；如果暂时不启用 Git，就把这些步骤当作命名检查点。

## Scope check

这份 spec 是一个单一的端到端功能：同一个桌面应用里完成文件导入、任务配置、ffmpeg 调用、结果反馈和打包分发。前后端虽然跨越多个文件，但都服务于同一个“单任务批量转换器”，不需要拆成多份 implementation plan。

## File Structure

### 前端文件

- Modify: `package.json:1-23` — 添加 dialog 插件依赖与前端测试脚本。
- Modify: `pnpm-lock.yaml` — 安装新前端依赖后同步锁文件。
- Create: `vitest.config.ts` — Vitest 配置，启用 Vue SFC 和 `jsdom` 环境。
- Create: `src/types/conversion.ts` — 前端共享类型：文件大类、任务状态、事件载荷、设置结构。
- Create: `src/constants/formats.ts` — 目标格式白名单和扩展名到文件大类的映射。
- Create: `src/composables/useConverterTask.ts` — 单任务状态与纯函数：识别文件大类、去重、混合类型拦截、开始条件判断、事件回写。
- Create: `src/composables/useConverterTask.test.ts` — 纯状态逻辑单元测试。
- Create: `src/services/tauri.ts` — 对 `invoke`、dialog、drag-drop、opener 的统一封装。
- Create: `src/components/DropZone.vue` — 点击选文件和拖拽状态 UI。
- Create: `src/components/FileList.vue` — 文件列表、逐文件状态、移除按钮。
- Create: `src/components/TaskConfigPanel.vue` — 目标格式、输出目录策略、开始/清空按钮。
- Create: `src/components/SettingsPanel.vue` — 默认输出目录的查看与修改。
- Create: `src/App.test.ts` — 根组件交互测试，覆盖文件导入与表单联动。
- Modify: `src/App.vue:1-159` — 用真实转换器界面替换 Tauri 默认欢迎页。

### 后端文件

- Modify: `src-tauri/Cargo.toml:1-25` — 添加 dialog 插件依赖。
- Modify: `src-tauri/Cargo.lock` — Rust 依赖解析结果会在引入 dialog 插件后更新。
- Modify: `src-tauri/tauri.conf.json:1-34` — 配置更合适的窗口尺寸与 `bundle.externalBin`。
- Modify: `src-tauri/capabilities/default.json:1-9` — 添加 `dialog:default` 权限。
- Create: `src-tauri/src/models.rs` — serde DTO：请求、设置、文件状态、汇总结果。
- Create: `src-tauri/src/settings.rs` — 默认输出目录的本地 JSON 读写。
- Create: `src-tauri/src/conversion/mod.rs` — conversion 模块出口。
- Create: `src-tauri/src/conversion/file_type.rs` — 扩展名到 `FileKind` 的映射与同类型校验。
- Create: `src-tauri/src/conversion/output_path.rs` — 输出目录策略、重名文件自动重命名。
- Create: `src-tauri/src/conversion/ffmpeg.rs` — 内置 ffmpeg 路径解析、命令参数构建、进程执行。
- Create: `src-tauri/src/conversion/service.rs` — 单任务串行执行、事件发射、汇总生成。
- Create: `src-tauri/src/commands.rs` — Tauri command 入口。
- Modify: `src-tauri/src/lib.rs:1-13` — 注册插件、模块和命令。
- Create: `src-tauri/bin/ffmpeg-x86_64-pc-windows-msvc.exe` — Windows sidecar 二进制，供 `externalBin` 打包使用。

## Implementation Tasks

### Task 1: 前端测试基线与任务状态

**Files:**
- Modify: `package.json:1-23`
- Create: `vitest.config.ts`
- Create: `src/types/conversion.ts`
- Create: `src/constants/formats.ts`
- Create: `src/composables/useConverterTask.ts`
- Test: `src/composables/useConverterTask.test.ts`

- [ ] **Step 1: Write the failing test**

```ts
import { describe, expect, it } from "vitest";
import type { AppSettings } from "../types/conversion";
import {
  addPathsToTask,
  canStartConversion,
  createEmptyTaskState,
} from "./useConverterTask";

describe("addPathsToTask", () => {
  it("keeps same-kind files and ignores duplicates", () => {
    const initial = createEmptyTaskState();
    const result = addPathsToTask(initial, [
      "C:/media/track.mp3",
      "C:/media/track.mp3",
      "C:/media/podcast.wav",
    ]);

    expect(result.state.kind).toBe("audio");
    expect(result.state.items).toHaveLength(2);
    expect(result.duplicates).toEqual(["C:/media/track.mp3"]);
    expect(result.unsupported).toEqual([]);
    expect(result.mixedKind).toBe(false);
  });

  it("rejects mixed file kinds", () => {
    const initial = createEmptyTaskState();
    const result = addPathsToTask(initial, [
      "C:/media/clip.mp4",
      "C:/media/poster.png",
    ]);

    expect(result.state.items).toHaveLength(0);
    expect(result.mixedKind).toBe(true);
  });
});

describe("canStartConversion", () => {
  it("requires output format, output strategy and default directory when needed", () => {
    const initial = createEmptyTaskState();
    const withFiles = addPathsToTask(initial, ["C:/media/track.mp3"]).state;
    const emptySettings: AppSettings = { defaultOutputDir: null };
    const configuredSettings: AppSettings = { defaultOutputDir: "D:/converted" };

    expect(canStartConversion(withFiles, configuredSettings)).toBe(false);
    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
          outputStrategy: "defaultDirectory",
        },
        emptySettings,
      ),
    ).toBe(false);
    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
          outputStrategy: "defaultDirectory",
        },
        configuredSettings,
      ),
    ).toBe(true);
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `pnpm vitest run src/composables/useConverterTask.test.ts`

Expected: FAIL with `Cannot find module './useConverterTask'` and missing Vitest command errors, because the test harness and implementation do not exist yet.

- [ ] **Step 3: Write minimal implementation**

`package.json`

```json
{
  "name": "file-convert",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vue-tsc --noEmit && vite build",
    "preview": "vite preview",
    "tauri": "tauri",
    "test:unit": "vitest run"
  },
  "dependencies": {
    "vue": "^3.5.13",
    "@tauri-apps/api": "^2",
    "@tauri-apps/plugin-dialog": "^2",
    "@tauri-apps/plugin-opener": "^2"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2",
    "@vitejs/plugin-vue": "^5.2.1",
    "@vue/test-utils": "^2.4.6",
    "jsdom": "^26.1.0",
    "typescript": "~5.6.2",
    "vite": "^6.0.3",
    "vitest": "^3.2.4",
    "vue-tsc": "^2.1.10"
  }
}
```

`vitest.config.ts`

```ts
import { defineConfig } from "vitest/config";
import vue from "@vitejs/plugin-vue";

export default defineConfig({
  plugins: [vue()],
  test: {
    environment: "jsdom",
    globals: true,
  },
});
```

`src/types/conversion.ts`

```ts
export type FileKind = "audio" | "video" | "image";
export type FileStatus = "queued" | "running" | "success" | "failed" | "skipped";
export type OutputStrategy = "defaultDirectory" | "sourceDirectory" | "taskDirectory";

export interface ConversionItem {
  id: string;
  inputPath: string;
  fileName: string;
  extension: string;
  kind: FileKind;
  status: FileStatus;
  message: string | null;
  outputPath: string | null;
}

export interface AppSettings {
  defaultOutputDir: string | null;
}

export interface FileStatusEvent {
  id: string;
  status: FileStatus;
  message: string | null;
  outputPath: string | null;
  completed: number;
  total: number;
}

export interface ConversionSummary {
  total: number;
  success: number;
  failed: number;
  skipped: number;
  outputDirectories: string[];
}

export interface ConvertRequest {
  inputPaths: string[];
  targetFormat: string;
  outputStrategy: OutputStrategy;
  taskDirectory: string | null;
}

export interface ConversionTaskState {
  kind: FileKind | null;
  outputFormat: string;
  outputStrategy: OutputStrategy | null;
  taskDirectory: string | null;
  items: ConversionItem[];
  isRunning: boolean;
  summary: ConversionSummary | null;
  error: string | null;
}
```

`src/constants/formats.ts`

```ts
import type { FileKind } from "../types/conversion";

export const FORMAT_OPTIONS: Record<FileKind, string[]> = {
  audio: ["mp3", "wav", "flac"],
  video: ["mp4", "mkv", "webm"],
  image: ["png", "jpg", "webp"],
};

export const EXTENSION_TO_KIND: Record<string, FileKind> = {
  mp3: "audio",
  wav: "audio",
  flac: "audio",
  aac: "audio",
  m4a: "audio",
  ogg: "audio",
  mp4: "video",
  mkv: "video",
  mov: "video",
  avi: "video",
  webm: "video",
  png: "image",
  jpg: "image",
  jpeg: "image",
  webp: "image",
  bmp: "image",
  gif: "image",
};
```

`src/composables/useConverterTask.ts`

```ts
import { EXTENSION_TO_KIND } from "../constants/formats";
import type {
  AppSettings,
  ConversionItem,
  ConversionSummary,
  ConversionTaskState,
  FileKind,
  FileStatusEvent,
} from "../types/conversion";

function normalisePath(inputPath: string): string {
  return inputPath.replaceAll("\\", "/");
}

function fileNameFromPath(inputPath: string): string {
  const parts = normalisePath(inputPath).split("/");
  return parts[parts.length - 1] ?? inputPath;
}

function extensionFromPath(inputPath: string): string {
  const fileName = fileNameFromPath(inputPath);
  const lastDot = fileName.lastIndexOf(".");
  return lastDot === -1 ? "" : fileName.slice(lastDot + 1).toLowerCase();
}

export function detectFileKind(inputPath: string): FileKind | null {
  const extension = extensionFromPath(inputPath);
  return EXTENSION_TO_KIND[extension] ?? null;
}

function buildItem(inputPath: string, kind: FileKind): ConversionItem {
  return {
    id: normalisePath(inputPath),
    inputPath,
    fileName: fileNameFromPath(inputPath),
    extension: extensionFromPath(inputPath),
    kind,
    status: "queued",
    message: null,
    outputPath: null,
  };
}

export function createEmptyTaskState(): ConversionTaskState {
  return {
    kind: null,
    outputFormat: "",
    outputStrategy: null,
    taskDirectory: null,
    items: [],
    isRunning: false,
    summary: null,
    error: null,
  };
}

export function addPathsToTask(
  state: ConversionTaskState,
  incomingPaths: string[],
): {
  state: ConversionTaskState;
  duplicates: string[];
  unsupported: string[];
  mixedKind: boolean;
} {
  const next: ConversionTaskState = {
    ...state,
    items: [...state.items],
    summary: null,
    error: null,
  };

  const duplicates: string[] = [];
  const unsupported: string[] = [];
  const accepted: ConversionItem[] = [];
  const existingIds = new Set(next.items.map((item) => item.id));
  let incomingKind: FileKind | null = null;

  for (const inputPath of incomingPaths) {
    const id = normalisePath(inputPath);
    if (existingIds.has(id)) {
      duplicates.push(inputPath);
      continue;
    }

    const kind = detectFileKind(inputPath);
    if (!kind) {
      unsupported.push(inputPath);
      continue;
    }

    if (!incomingKind) {
      incomingKind = kind;
    } else if (incomingKind !== kind) {
      return { state, duplicates, unsupported, mixedKind: true };
    }

    if (state.kind && state.kind !== kind) {
      return { state, duplicates, unsupported, mixedKind: true };
    }

    accepted.push(buildItem(inputPath, kind));
    existingIds.add(id);
  }

  if (accepted.length > 0) {
    next.kind = next.kind ?? accepted[0].kind;
    next.items.push(...accepted);
  }

  return {
    state: next,
    duplicates,
    unsupported,
    mixedKind: false,
  };
}

export function canStartConversion(
  state: ConversionTaskState,
  settings: AppSettings,
): boolean {
  if (state.items.length === 0 || state.isRunning || !state.kind) {
    return false;
  }

  if (!state.outputFormat || !state.outputStrategy) {
    return false;
  }

  if (state.outputStrategy === "defaultDirectory" && !settings.defaultOutputDir) {
    return false;
  }

  if (state.outputStrategy === "taskDirectory" && !state.taskDirectory) {
    return false;
  }

  return true;
}

export function applyFileStatus(
  state: ConversionTaskState,
  event: FileStatusEvent,
): ConversionTaskState {
  return {
    ...state,
    items: state.items.map((item) =>
      item.id === event.id
        ? {
            ...item,
            status: event.status,
            message: event.message,
            outputPath: event.outputPath,
          }
        : item,
    ),
  };
}

export function applySummary(
  state: ConversionTaskState,
  summary: ConversionSummary,
): ConversionTaskState {
  return {
    ...state,
    isRunning: false,
    summary,
  };
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `pnpm vitest run src/composables/useConverterTask.test.ts`

Expected: PASS with 3 passing tests.

- [ ] **Step 5: Commit**

```bash
git add package.json pnpm-lock.yaml vitest.config.ts src/types/conversion.ts src/constants/formats.ts src/composables/useConverterTask.ts src/composables/useConverterTask.test.ts
git commit -m "test: add frontend task state foundation"
```

### Task 2: Rust 纯规则层：文件类型与输出路径

**Files:**
- Create: `src-tauri/src/models.rs`
- Create: `src-tauri/src/conversion/mod.rs`
- Create: `src-tauri/src/conversion/file_type.rs`
- Create: `src-tauri/src/conversion/output_path.rs`
- Test: inline `#[cfg(test)]` modules in `file_type.rs` and `output_path.rs`

- [ ] **Step 1: Write the failing test**

`src-tauri/src/conversion/file_type.rs`

```rust
use std::path::Path;

use crate::models::FileKind;

#[cfg(test)]
mod tests {
    use super::{detect_file_kind, ensure_uniform_kind};
    use crate::models::FileKind;
    use std::path::PathBuf;

    #[test]
    fn detects_supported_extensions() {
        assert_eq!(detect_file_kind(Path::new("clip.mp4")), Some(FileKind::Video));
        assert_eq!(detect_file_kind(Path::new("song.mp3")), Some(FileKind::Audio));
        assert_eq!(detect_file_kind(Path::new("poster.png")), Some(FileKind::Image));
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
}
```

`src-tauri/src/conversion/output_path.rs`

```rust
use std::path::{Path, PathBuf};

use crate::models::OutputStrategy;

#[cfg(test)]
mod tests {
    use super::{build_output_path, uniquify_output_path};
    use crate::models::OutputStrategy;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};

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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml conversion::file_type::tests::detects_supported_extensions -- --exact`

Expected: FAIL with unresolved imports because `models.rs` and the helper functions do not exist yet.

- [ ] **Step 3: Write minimal implementation**

`src-tauri/src/models.rs`

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Audio,
    Video,
    Image,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FileStatus {
    Queued,
    Running,
    Success,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OutputStrategy {
    DefaultDirectory,
    SourceDirectory,
    TaskDirectory,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub default_output_dir: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_output_dir: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input_paths: Vec<String>,
    pub target_format: String,
    pub output_strategy: OutputStrategy,
    pub task_directory: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileStatusEvent {
    pub id: String,
    pub status: FileStatus,
    pub message: Option<String>,
    pub output_path: Option<String>,
    pub completed: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertSummary {
    pub total: usize,
    pub success: usize,
    pub failed: usize,
    pub skipped: usize,
    pub output_directories: Vec<String>,
}
```

`src-tauri/src/conversion/mod.rs`

```rust
pub mod file_type;
pub mod output_path;
```

`src-tauri/src/conversion/file_type.rs`

```rust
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
    fn rejects_mixed_file_kinds() {
        let error = ensure_uniform_kind(&[
            PathBuf::from("C:/media/clip.mp4"),
            PathBuf::from("C:/media/poster.png"),
        ])
        .unwrap_err();

        assert!(error.contains("同类型"));
    }
}
```

`src-tauri/src/conversion/output_path.rs`

```rust
use std::path::{Path, PathBuf};

use crate::models::OutputStrategy;

pub fn build_output_path(
    input_path: &Path,
    target_format: &str,
    output_strategy: &OutputStrategy,
    default_directory: Option<&Path>,
    task_directory: Option<&Path>,
) -> Result<PathBuf, String> {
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
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --manifest-path src-tauri/Cargo.toml conversion::file_type::tests::detects_supported_extensions -- --exact`

Expected: PASS, and running full `cargo test --manifest-path src-tauri/Cargo.toml` should show both `file_type` and `output_path` tests passing.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/models.rs src-tauri/src/conversion/mod.rs src-tauri/src/conversion/file_type.rs src-tauri/src/conversion/output_path.rs
git commit -m "test: add backend conversion rules"
```

### Task 3: 设置持久化与 ffmpeg 执行服务

**Files:**
- Create: `src-tauri/src/settings.rs`
- Create: `src-tauri/src/conversion/ffmpeg.rs`
- Create: `src-tauri/src/conversion/service.rs`
- Modify: `src-tauri/src/conversion/mod.rs`
- Test: inline `#[cfg(test)]` modules in the new Rust files

- [ ] **Step 1: Write the failing test**

`src-tauri/src/settings.rs`

```rust
use crate::models::AppSettings;

#[cfg(test)]
mod tests {
    use super::{load_settings_from_path, save_settings_to_path};
    use crate::models::AppSettings;
    use std::time::{SystemTime, UNIX_EPOCH};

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
```

`src-tauri/src/conversion/ffmpeg.rs`

```rust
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
```

`src-tauri/src/conversion/service.rs`

```rust
#[cfg(test)]
mod tests {
    use super::prepare_jobs;
    use crate::models::{AppSettings, ConvertRequest, OutputStrategy};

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
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml settings::tests::round_trips_settings_file -- --exact`

Expected: FAIL because settings and ffmpeg helpers have not been implemented yet.

- [ ] **Step 3: Write minimal implementation**

`src-tauri/src/settings.rs`

```rust
use std::{fs, path::{Path, PathBuf}};

use tauri::{AppHandle, Manager};

use crate::models::AppSettings;

pub fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|err| err.to_string())?;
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
```

`src-tauri/src/conversion/ffmpeg.rs`

```rust
use std::{path::{Path, PathBuf}, process::Command};

use tauri::{AppHandle, Manager};

pub fn ffmpeg_binary_path(app: &AppHandle) -> Result<PathBuf, String> {
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|err| err.to_string())?;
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
```

`src-tauri/src/conversion/service.rs`

```rust
use std::{collections::BTreeSet, path::PathBuf};

use tauri::{AppHandle, Emitter, Window};

use crate::{
    models::{AppSettings, ConvertRequest, ConvertSummary, FileKind, FileStatus, FileStatusEvent, OutputStrategy},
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
    pub kind: FileKind,
    pub jobs: Vec<PreparedJob>,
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

    let default_directory = settings.default_output_dir.as_ref().map(PathBuf::from);
    let task_directory = request.task_directory.as_ref().map(PathBuf::from);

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

    Ok(PreparedTask { kind, jobs })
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
}
```

`src-tauri/src/conversion/mod.rs`

```rust
pub mod ffmpeg;
pub mod file_type;
pub mod output_path;
pub mod service;
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: PASS with settings, ffmpeg arg builder, prepare_jobs, file_type and output_path tests all passing.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/settings.rs src-tauri/src/conversion/mod.rs src-tauri/src/conversion/ffmpeg.rs src-tauri/src/conversion/service.rs
git commit -m "feat: add settings and ffmpeg service"
```

### Task 4: Tauri 命令面、权限与 sidecar 打包

**Files:**
- Modify: `src-tauri/Cargo.toml:1-25`
- Modify: `src-tauri/tauri.conf.json:1-34`
- Modify: `src-tauri/capabilities/default.json:1-9`
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs:1-13`
- Create: `src-tauri/bin/ffmpeg-x86_64-pc-windows-msvc.exe`

- [ ] **Step 1: Add the sidecar binary and configuration files**

把 Windows ffmpeg 可执行文件放到这个精确路径：

`src-tauri/bin/ffmpeg-x86_64-pc-windows-msvc.exe`

`src-tauri/tauri.conf.json`

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "file-convert",
  "version": "0.1.0",
  "identifier": "com.jachin.file-convert",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "文件转换器",
        "width": 1280,
        "height": 820,
        "resizable": true
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "externalBin": ["bin/ffmpeg"],
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ]
  }
}
```

`src-tauri/capabilities/default.json`

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Capability for the main window",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "dialog:default",
    "opener:default"
  ]
}
```

- [ ] **Step 2: Run build check to verify the crate is not wired yet**

Run: `cargo check --manifest-path src-tauri/Cargo.toml`

Expected: FAIL because `commands.rs` and the dialog plugin registration are still missing.

- [ ] **Step 3: Write the command surface and plugin wiring**

`src-tauri/Cargo.toml`

```toml
[package]
name = "file-convert"
version = "0.1.0"
description = "A Tauri App"
authors = ["you"]
edition = "2021"

[lib]
name = "file_convert_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
tauri-plugin-dialog = "2"
tauri-plugin-opener = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

`src-tauri/src/commands.rs`

```rust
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
    let settings = AppSettings {
        default_output_dir: path,
    };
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
```

`src-tauri/src/lib.rs`

```rust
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
```

- [ ] **Step 4: Run build check to verify it passes**

Run: `cargo check --manifest-path src-tauri/Cargo.toml`

Expected: PASS. The crate should compile with the dialog plugin, command module and sidecar config in place.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json src-tauri/capabilities/default.json src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/bin/ffmpeg-x86_64-pc-windows-msvc.exe
git commit -m "feat: wire tauri commands and bundled ffmpeg"
```

### Task 5: Vue 界面与 Tauri API 集成

**Files:**
- Create: `src/services/tauri.ts`
- Create: `src/components/DropZone.vue`
- Create: `src/components/FileList.vue`
- Create: `src/components/TaskConfigPanel.vue`
- Create: `src/components/SettingsPanel.vue`
- Test: `src/App.test.ts`
- Modify: `src/App.vue:1-159`

- [ ] **Step 1: Write the failing UI test**

`src/App.test.ts`

```ts
import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.vue";

vi.mock("./services/tauri", () => ({
  loadSettings: vi.fn(async () => ({ defaultOutputDir: "D:/converted" })),
  saveDefaultOutputDir: vi.fn(async (path: string | null) => ({ defaultOutputDir: path })),
  pickFiles: vi.fn(async () => ["C:/media/one.mp3", "C:/media/two.wav"]),
  pickFolder: vi.fn(async () => "D:/task-output"),
  revealOutput: vi.fn(async () => undefined),
  runConversion: vi.fn(async () => ({
    total: 2,
    success: 2,
    failed: 0,
    skipped: 0,
    outputDirectories: ["D:/task-output"],
  })),
  listenForDragDrop: vi.fn(async () => () => {}),
  listenForFileStatus: vi.fn(async () => () => {}),
  listenForTaskSummary: vi.fn(async () => () => {}),
}));

describe("App", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("imports files and enables start after format and strategy are selected", async () => {
    const wrapper = mount(App);
    await flushPromises();

    await wrapper.get('[data-test="drop-zone"]').trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("one.mp3");
    expect(wrapper.text()).toContain("two.wav");

    await wrapper.get('[data-test="format-select"]').setValue("flac");
    await wrapper.get('[data-test="strategy-select"]').setValue("defaultDirectory");

    expect(wrapper.get('[data-test="start-button"]').attributes("disabled")).toBeUndefined();
  });

  it("shows the task directory picker only for taskDirectory strategy", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[data-test="drop-zone"]').trigger("click");
    await flushPromises();

    await wrapper.get('[data-test="strategy-select"]').setValue("taskDirectory");

    expect(wrapper.text()).toContain("选择本次输出目录");
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `pnpm vitest run src/App.test.ts`

Expected: FAIL because `src/services/tauri.ts` and the new Vue components do not exist yet.

- [ ] **Step 3: Write minimal implementation**

`src/services/tauri.ts`

```ts
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import type {
  AppSettings,
  ConversionSummary,
  ConvertRequest,
  FileStatusEvent,
} from "../types/conversion";

export async function pickFiles(): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
  });

  if (!selected) {
    return [];
  }

  return Array.isArray(selected) ? selected : [selected];
}

export async function pickFolder(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
  });

  return typeof selected === "string" ? selected : null;
}

export async function loadSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_settings");
}

export async function saveDefaultOutputDir(path: string | null): Promise<AppSettings> {
  return invoke<AppSettings>("update_default_output_dir", { path });
}

export async function runConversion(request: ConvertRequest): Promise<ConversionSummary> {
  return invoke<ConversionSummary>("run_conversion", { request });
}

export async function listenForDragDrop(handler: (paths: string[]) => void): Promise<() => void> {
  return getCurrentWindow().onDragDropEvent((event) => {
    if (event.payload.type === "drop") {
      handler(event.payload.paths);
    }
  });
}

export async function listenForFileStatus(
  handler: (payload: FileStatusEvent) => void,
): Promise<() => void> {
  return getCurrentWindow().listen<FileStatusEvent>("conversion://file-status", (event) => {
    handler(event.payload);
  });
}

export async function listenForTaskSummary(
  handler: (payload: ConversionSummary) => void,
): Promise<() => void> {
  return getCurrentWindow().listen<ConversionSummary>("conversion://task-summary", (event) => {
    handler(event.payload);
  });
}

export async function revealOutput(path: string): Promise<void> {
  await openPath(path);
}
```

`src/components/DropZone.vue`

```vue
<script setup lang="ts">
defineProps<{
  isDragging: boolean;
}>();

const emit = defineEmits<{
  pick: [];
}>();
</script>

<template>
  <button
    data-test="drop-zone"
    class="drop-zone"
    :class="{ 'drop-zone--active': isDragging }"
    type="button"
    @click="emit('pick')"
  >
    <strong>选择文件或拖入文件</strong>
    <span>当前任务仅支持同一种大类的文件</span>
  </button>
</template>

<style scoped>
.drop-zone {
  width: 100%;
  min-height: 144px;
  border: 2px dashed #4f46e5;
  border-radius: 16px;
  background: #eef2ff;
  color: #1f2937;
  display: grid;
  gap: 8px;
  place-items: center;
  padding: 24px;
}

.drop-zone--active {
  background: #dbeafe;
}
</style>
```

`src/components/FileList.vue`

```vue
<script setup lang="ts">
import type { ConversionItem } from "../types/conversion";

defineProps<{
  items: ConversionItem[];
}>();

const emit = defineEmits<{
  remove: [id: string];
}>();
</script>

<template>
  <section class="panel">
    <h2>文件列表</h2>
    <p v-if="items.length === 0">尚未添加文件</p>
    <ul v-else class="file-list">
      <li v-for="item in items" :key="item.id" class="file-row">
        <div>
          <strong>{{ item.fileName }}</strong>
          <div class="meta">{{ item.status }}<span v-if="item.message"> · {{ item.message }}</span></div>
          <div v-if="item.outputPath" class="meta">{{ item.outputPath }}</div>
        </div>
        <button type="button" @click="emit('remove', item.id)">移除</button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.panel {
  background: #ffffff;
  border-radius: 16px;
  padding: 20px;
}

.file-list {
  list-style: none;
  display: grid;
  gap: 12px;
  padding: 0;
  margin: 0;
}

.file-row {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  border: 1px solid #e5e7eb;
  border-radius: 12px;
  padding: 12px;
}

.meta {
  color: #6b7280;
  font-size: 14px;
}
</style>
```

`src/components/TaskConfigPanel.vue`

```vue
<script setup lang="ts">
import type { FileKind, OutputStrategy } from "../types/conversion";

defineProps<{
  kind: FileKind | null;
  availableFormats: string[];
  outputFormat: string;
  outputStrategy: OutputStrategy | null;
  taskDirectory: string | null;
  canStart: boolean;
  isRunning: boolean;
}>();

const emit = defineEmits<{
  setFormat: [value: string];
  setStrategy: [value: OutputStrategy];
  pickTaskDirectory: [];
  start: [];
  clear: [];
}>();
</script>

<template>
  <section class="panel">
    <h2>转换配置</h2>
    <p>当前类型：{{ kind ?? "未识别" }}</p>

    <label class="field">
      <span>目标格式</span>
      <select
        data-test="format-select"
        :value="outputFormat"
        :disabled="!kind || isRunning"
        @change="emit('setFormat', ($event.target as HTMLSelectElement).value)"
      >
        <option value="">请选择</option>
        <option v-for="format in availableFormats" :key="format" :value="format">
          {{ format }}
        </option>
      </select>
    </label>

    <label class="field">
      <span>输出目录</span>
      <select
        data-test="strategy-select"
        :value="outputStrategy ?? ''"
        :disabled="!kind || isRunning"
        @change="emit('setStrategy', ($event.target as HTMLSelectElement).value as OutputStrategy)"
      >
        <option value="">请选择</option>
        <option value="defaultDirectory">应用默认路径</option>
        <option value="sourceDirectory">源文件目录</option>
        <option value="taskDirectory">当前任务一次性路径</option>
      </select>
    </label>

    <div v-if="outputStrategy === 'taskDirectory'" class="field">
      <span>本次输出目录</span>
      <button data-test="pick-task-directory" type="button" @click="emit('pickTaskDirectory')">
        选择本次输出目录
      </button>
      <small>{{ taskDirectory ?? "尚未选择" }}</small>
    </div>

    <div class="actions">
      <button data-test="start-button" type="button" :disabled="!canStart" @click="emit('start')">
        {{ isRunning ? "转换中..." : "开始转换" }}
      </button>
      <button type="button" :disabled="isRunning" @click="emit('clear')">清空任务</button>
    </div>
  </section>
</template>

<style scoped>
.panel {
  background: #ffffff;
  border-radius: 16px;
  padding: 20px;
  display: grid;
  gap: 16px;
}

.field {
  display: grid;
  gap: 8px;
}

.actions {
  display: flex;
  gap: 12px;
}
</style>
```

`src/components/SettingsPanel.vue`

```vue
<script setup lang="ts">
defineProps<{
  defaultOutputDir: string | null;
}>();

const emit = defineEmits<{
  pickDefaultDirectory: [];
  clearDefaultDirectory: [];
}>();
</script>

<template>
  <section class="panel">
    <h2>设置</h2>
    <p>默认输出目录：{{ defaultOutputDir ?? "尚未配置" }}</p>
    <div class="actions">
      <button type="button" @click="emit('pickDefaultDirectory')">设置默认目录</button>
      <button type="button" @click="emit('clearDefaultDirectory')">清空默认目录</button>
    </div>
  </section>
</template>

<style scoped>
.panel {
  background: #ffffff;
  border-radius: 16px;
  padding: 20px;
  display: grid;
  gap: 12px;
}

.actions {
  display: flex;
  gap: 12px;
}
</style>
```

`src/App.vue`

```vue
<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from "vue";
import DropZone from "./components/DropZone.vue";
import FileList from "./components/FileList.vue";
import SettingsPanel from "./components/SettingsPanel.vue";
import TaskConfigPanel from "./components/TaskConfigPanel.vue";
import { FORMAT_OPTIONS } from "./constants/formats";
import {
  addPathsToTask,
  applyFileStatus,
  applySummary,
  canStartConversion,
  createEmptyTaskState,
} from "./composables/useConverterTask";
import {
  listenForDragDrop,
  listenForFileStatus,
  listenForTaskSummary,
  loadSettings,
  pickFiles,
  pickFolder,
  revealOutput,
  runConversion,
  saveDefaultOutputDir,
} from "./services/tauri";
import type { AppSettings, ConversionTaskState, OutputStrategy } from "./types/conversion";

const task = reactive<ConversionTaskState>(createEmptyTaskState());
const settings = reactive<AppSettings>({ defaultOutputDir: null });
const isDragging = ref(false);
const duplicates = ref<string[]>([]);
const unsupported = ref<string[]>([]);
const mixedKind = ref(false);
const unlisten: Array<() => void | Promise<void>> = [];

const availableFormats = computed(() => (task.kind ? FORMAT_OPTIONS[task.kind] : []));
const canStart = computed(() => canStartConversion(task, settings));

function replaceTask(next: ConversionTaskState) {
  Object.assign(task, next);
}

function handleIncomingPaths(paths: string[]) {
  const result = addPathsToTask(task, paths);
  replaceTask(result.state);
  duplicates.value = result.duplicates;
  unsupported.value = result.unsupported;
  mixedKind.value = result.mixedKind;
}

async function handlePickFiles() {
  const paths = await pickFiles();
  handleIncomingPaths(paths);
}

async function handlePickTaskDirectory() {
  const selected = await pickFolder();
  if (selected) {
    task.taskDirectory = selected;
  }
}

async function handlePickDefaultDirectory() {
  const selected = await pickFolder();
  if (!selected) {
    return;
  }

  const updated = await saveDefaultOutputDir(selected);
  settings.defaultOutputDir = updated.defaultOutputDir;
}

async function handleClearDefaultDirectory() {
  const updated = await saveDefaultOutputDir(null);
  settings.defaultOutputDir = updated.defaultOutputDir;
}

function handleRemove(id: string) {
  task.items = task.items.filter((item) => item.id !== id);
  if (task.items.length === 0) {
    replaceTask(createEmptyTaskState());
  }
}

function handleClear() {
  replaceTask(createEmptyTaskState());
  duplicates.value = [];
  unsupported.value = [];
  mixedKind.value = false;
}

async function handleStart() {
  task.isRunning = true;
  task.summary = null;
  task.error = null;

  try {
    const summary = await runConversion({
      inputPaths: task.items.map((item) => item.inputPath),
      targetFormat: task.outputFormat,
      outputStrategy: task.outputStrategy as OutputStrategy,
      taskDirectory: task.taskDirectory,
    });
    replaceTask(applySummary(task, summary));
  } catch (error) {
    task.isRunning = false;
    task.error = error instanceof Error ? error.message : String(error);
  }
}

async function openFirstOutputDirectory() {
  const first = task.summary?.outputDirectories[0];
  if (first) {
    await revealOutput(first);
  }
}

onMounted(async () => {
  const loaded = await loadSettings();
  settings.defaultOutputDir = loaded.defaultOutputDir;

  unlisten.push(await listenForDragDrop((paths) => {
    isDragging.value = false;
    handleIncomingPaths(paths);
  }));

  unlisten.push(await listenForFileStatus((payload) => {
    replaceTask(applyFileStatus(task, payload));
  }));

  unlisten.push(await listenForTaskSummary((payload) => {
    replaceTask(applySummary(task, payload));
  }));
});

onUnmounted(() => {
  for (const dispose of unlisten) {
    void dispose();
  }
});
</script>

<template>
  <main class="page">
    <header class="hero">
      <h1>文件转换器</h1>
      <p>支持音频、视频、图片的同类型批量转换</p>
    </header>

    <div class="layout">
      <aside class="sidebar">
        <SettingsPanel
          :default-output-dir="settings.defaultOutputDir"
          @pick-default-directory="handlePickDefaultDirectory"
          @clear-default-directory="handleClearDefaultDirectory"
        />
        <TaskConfigPanel
          :kind="task.kind"
          :available-formats="availableFormats"
          :output-format="task.outputFormat"
          :output-strategy="task.outputStrategy"
          :task-directory="task.taskDirectory"
          :can-start="canStart"
          :is-running="task.isRunning"
          @set-format="task.outputFormat = $event"
          @set-strategy="task.outputStrategy = $event"
          @pick-task-directory="handlePickTaskDirectory"
          @start="handleStart"
          @clear="handleClear"
        />
      </aside>

      <section class="content">
        <DropZone :is-dragging="isDragging" @pick="handlePickFiles" />

        <p v-if="mixedKind" class="warning">当前任务仅支持同类型文件</p>
        <p v-if="duplicates.length > 0" class="hint">已忽略重复文件：{{ duplicates.join("、") }}</p>
        <p v-if="unsupported.length > 0" class="warning">不支持的文件：{{ unsupported.join("、") }}</p>
        <p v-if="task.error" class="warning">{{ task.error }}</p>

        <FileList :items="task.items" @remove="handleRemove" />

        <section v-if="task.summary" class="panel summary">
          <h2>转换结果</h2>
          <p>
            总数 {{ task.summary.total }} / 成功 {{ task.summary.success }} / 失败 {{ task.summary.failed }} /
            跳过 {{ task.summary.skipped }}
          </p>
          <button type="button" @click="openFirstOutputDirectory">打开输出目录</button>
        </section>
      </section>
    </div>
  </main>
</template>

<style scoped>
:global(body) {
  margin: 0;
  background: #f3f4f6;
  color: #111827;
  font-family: Inter, system-ui, sans-serif;
}

.page {
  min-height: 100vh;
  padding: 24px;
}

.hero {
  margin-bottom: 24px;
}

.layout {
  display: grid;
  grid-template-columns: 320px 1fr;
  gap: 24px;
}

.sidebar,
.content {
  display: grid;
  gap: 16px;
  align-content: start;
}

.panel {
  background: #ffffff;
  border-radius: 16px;
  padding: 20px;
}

.warning {
  color: #b91c1c;
}

.hint {
  color: #1d4ed8;
}

.summary {
  display: grid;
  gap: 12px;
}
</style>
```

- [ ] **Step 4: Run test to verify it passes**

Run: `pnpm vitest run src/App.test.ts src/composables/useConverterTask.test.ts`

Expected: PASS with root UI flow and task-state tests all green.

- [ ] **Step 5: Commit**

```bash
git add src/services/tauri.ts src/components/DropZone.vue src/components/FileList.vue src/components/TaskConfigPanel.vue src/components/SettingsPanel.vue src/App.vue src/App.test.ts
git commit -m "feat: add converter desktop UI"
```



### Task 6: 整体验证与 Windows 打包验收

**Files:**
- Modify: none required unless verification uncovers defects

- [ ] **Step 1: Run the frontend unit suite**

Run: `pnpm test:unit`

Expected: PASS with `src/App.test.ts` and `src/composables/useConverterTask.test.ts` both green.

- [ ] **Step 2: Run the Rust test suite**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: PASS with file type, output path, settings, ffmpeg arg builder and prepare_jobs tests all green.

- [ ] **Step 3: Run the production frontend build**

Run: `pnpm build`

Expected: PASS with `dist/` generated and no TypeScript errors.

- [ ] **Step 4: Build the Windows desktop bundle with the ffmpeg sidecar**

Run: `pnpm tauri build`

Expected: PASS. The build output should include the packaged app, and the bundled resources should contain `ffmpeg.exe` copied from `src-tauri/bin/ffmpeg-x86_64-pc-windows-msvc.exe` via `bundle.externalBin`.

- [ ] **Step 5: Perform the manual smoke test against the spec**

使用真实文件完成以下清单：

1. 音频批次：导入两个音频文件，选择 `flac`，确认成功转换。
2. 视频批次：导入两个视频文件，选择 `mkv`，确认成功转换。
3. 图片批次：导入两个图片文件，选择 `webp`，确认成功转换。
4. 拖入一个视频和一个图片，确认界面提示“当前任务仅支持同类型文件”。
5. 三次分别验证输出目录策略：应用默认路径、源文件目录、一次性路径。
6. 导入重复路径文件，确认界面去重。
7. 导入已经是目标格式的文件，确认该文件状态为 `skipped` 且消息为“已是目标格式”。
8. 转换完成后点击“打开输出目录”，确认系统资源管理器打开正确路径。

- [ ] **Step 6: Commit**

```bash
git add package.json vitest.config.ts src src-tauri
git commit -m "feat: ship windows file converter"
```
