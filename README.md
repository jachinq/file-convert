# File Convert

一个基于 Tauri 2、Vue 3、Rust 和 FFmpeg 构建的本地文件批量转换工具，面向音频、视频、图片的同类批量处理场景。

当前版本：`1.0.4`

## 项目简介

`File Convert` 提供一个桌面端图形界面，用于完成常见媒体文件转换任务。用户可以将文件拖入应用，选择目标格式与输出策略，然后执行批量转换。转换过程中，界面会实时显示每个文件的状态，并在任务结束后给出汇总结果。

从当前代码实现来看，该项目重点覆盖以下场景：

- 同类型文件的批量转换
- 本地拖拽导入与手动选择文件
- 自定义输出目录策略
- 默认输出目录持久化保存
- 转换进度与结果汇总展示
- 打开输出目录

## 功能特性

- 支持拖拽文件到窗口，或通过文件选择器手动导入
- 单次任务仅允许同一种文件类型，不支持音频、视频、图片混合处理
- 自动识别重复文件并忽略
- 自动识别不支持的文件类型并提示
- 支持保存“默认输出目录”
- 支持三种输出目录策略
- 转换过程中展示文件级状态：排队中、执行中、成功、失败、跳过
- 转换完成后展示成功、失败、跳过数量，并支持打开输出目录
- 视频转换会优先尝试使用可用的 GPU 编码器，失败时自动回退到 CPU

## 支持格式

### 输入文件类型识别

当前代码中可识别的输入扩展名如下：

- 音频：`mp3`、`wav`、`flac`、`aac`、`m4a`、`ogg`
- 视频：`mp4`、`mkv`、`mov`、`avi`、`webm`
- 图片：`png`、`jpg`、`jpeg`、`webp`、`bmp`、`gif`

### 可选输出格式

- 音频：`mp3`、`wav`、`flac`
- 视频：`mp4`、`mkv`、`webm`
- 图片：`png`、`jpg`、`webp`

## 输出目录策略

应用当前支持以下三种输出目录策略：

- **应用默认路径**：使用应用设置中的默认输出目录
- **源文件目录**：输出到源文件所在目录
- **当前任务一次性路径**：为本次任务临时指定一个输出目录

补充说明：

- 当选择“应用默认路径”时，必须先在“偏好设置”中配置默认输出目录
- 当选择“当前任务一次性路径”时，必须先选择本次输出目录
- 如果输入文件本身已经是目标格式，该文件会被标记为“跳过”

## 使用方式

1. 启动应用
2. 拖入文件，或点击输入区域选择文件
3. 确保当前任务中的文件属于同一类型
4. 选择目标格式
5. 选择输出目录策略
6. 如有需要，配置默认输出目录或本次任务输出目录
7. 点击“开始转换”
8. 转换完成后查看结果汇总，并可直接打开输出目录

## 技术栈

### 前端

- Vue 3
- TypeScript
- Vite
- `@tauri-apps/api`
- `@tauri-apps/plugin-dialog`
- `@tauri-apps/plugin-opener`

### 桌面端 / 后端

- Tauri 2
- Rust 2021
- `serde` / `serde_json`
- `winapi`
- 内置 `FFmpeg`

### 测试

- Vitest
- `@vue/test-utils`
- `jsdom`

## 本地开发

### 安装依赖

```bash
pnpm install
```

### 启动前端开发服务器

```bash
pnpm dev
```

### 启动桌面应用开发模式

```bash
pnpm tauri dev
```

### 构建前端

```bash
pnpm build
```

### 运行单元测试

```bash
pnpm test:unit
```

### 打包桌面应用

```bash
pnpm tauri build
```

## 项目结构

```text
file-convert/
├─ src/                      # Vue 前端代码
│  ├─ components/            # 界面组件
│  ├─ composables/           # 任务状态与业务组合逻辑
│  ├─ constants/             # 格式映射等常量
│  ├─ services/              # Tauri 调用封装
│  ├─ types/                 # 前端类型定义
│  ├─ App.vue                # 主界面
│  └─ App.test.ts            # 前端界面测试
├─ src-tauri/                # Tauri / Rust 工程
│  ├─ bin/                   # 打包时使用的外部二进制文件
│  ├─ src/
│  │  ├─ commands.rs         # Tauri 命令入口
│  │  ├─ settings.rs         # 应用设置读写
│  │  ├─ models.rs           # Rust 端数据模型
│  │  └─ conversion/         # 转换核心逻辑
│  ├─ Cargo.toml
│  └─ tauri.conf.json
├─ smoketest/                # 用于手工验证的示例文件
├─ package.json
└─ README.md
```

## 关键实现说明

- 前端主界面位于 `src/App.vue`
- 文件任务状态逻辑位于 `src/composables/useConverterTask.ts`
- 前端与 Tauri 通信封装位于 `src/services/tauri.ts`
- Tauri 命令入口位于 `src-tauri/src/commands.rs`
- 转换任务调度位于 `src-tauri/src/conversion/service.rs`
- `FFmpeg` 调用与视频编码器选择位于 `src-tauri/src/conversion/ffmpeg.rs`
- 文件类型识别位于 `src-tauri/src/conversion/file_type.rs`
- 应用设置持久化位于 `src-tauri/src/settings.rs`

## 注意事项

- 当前项目在代码中内置并查找的是 `ffmpeg.exe`，仓库内已有 `src-tauri/bin/ffmpeg-x86_64-pc-windows-msvc.exe`，实现主要面向 `Windows` 环境打包与运行
- 视频输出格式为 `mp4`、`mkv`、`webm` 时，会优先探测可用的 `GPU` 编码器；若不可用或执行失败，会自动回退到 `CPU`
- 默认输出目录会保存到应用配置目录中的 `settings.json`
- `Vite` 开发端口固定为 `1420`，`Tauri` 开发配置中也依赖该端口
- 仓库中包含 `dist/`、`target/` 等构建产物目录，阅读或协作时通常只需关注 `src/` 与 `src-tauri/src/`

## 测试与验证建议

可以将测试的转换文件放置到仓库中的 `smoketest/` 目录做基本手工验证，例如：

- 音频转音频
- 视频转视频
- 图片转图片
- 相同目标格式文件是否会被正确跳过
- 不同输出目录策略是否符合预期

