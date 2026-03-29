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
  openExternalUrl,
  pickFiles,
  pickFolder,
  revealOutput,
  runConversion,
  saveDefaultOutputDir,
} from "./services/tauri";
import type { AppSettings, ConversionTaskState, OutputStrategy } from "./types/conversion";

const APP_VERSION = "1.0.4";
const APP_AUTHOR = "jachin";
const GITHUB_REPOSITORY_URL = "https://github.com/jachinq/file-convert";
const FEEDBACK_URL = "https://github.com/jachinq/file-convert/issues";
const CHANGELOG_URL = "https://github.com/jachinq/file-convert/releases";

const task = reactive<ConversionTaskState>(createEmptyTaskState());
const settings = reactive<AppSettings>({ defaultOutputDir: null });
const isDragging = ref(false);
const duplicates = ref<string[]>([]);
const unsupported = ref<string[]>([]);
const mixedKind = ref(false);
const unlisten: Array<() => void | Promise<void>> = [];

// const strategyLabels: Record<OutputStrategy, string> = {
//   defaultDirectory: "默认目录",
//   sourceDirectory: "源文件目录",
//   taskDirectory: "本次任务目录",
// };

const availableFormats = computed(() => (task.kind ? FORMAT_OPTIONS[task.kind] : []));
const canStart = computed(() => canStartConversion(task, settings));
const progressText = computed(() => {
  if (task.progressTotal === 0) {
    return task.isRunning ? "等待后端返回进度" : "暂无进行中的任务";
  }

  return `已完成 ${task.progressCompleted} / ${task.progressTotal}`;
});
const isAboutOpen = ref(false);

const notices = computed(() => {
  const result: Array<{ text: string; tone: "warning" | "info" | "danger" }> = [];

  if (mixedKind.value) {
    result.push({ text: "单次任务仅支持同类型文件，请不要混合不同种类的文件。", tone: "warning" });
  }
  if (duplicates.value.length > 0) {
    result.push({ text: `已忽略重复文件：${duplicates.value.join("、")}`, tone: "info" });
  }
  if (unsupported.value.length > 0) {
    result.push({ text: `不支持的文件：${unsupported.value.join("、")}`, tone: "danger" });
  }
  if (task.error) {
    result.push({ text: task.error, tone: "danger" });
  }

  return result;
});

function replaceTask(next: ConversionTaskState) {
  Object.assign(task, next);
}

function setTaskError(error: unknown) {
  task.error = error instanceof Error ? error.message : String(error);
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
  try {
    const selected = await pickFolder();
    if (!selected) {
      return;
    }

    const updated = await saveDefaultOutputDir(selected);
    settings.defaultOutputDir = updated.defaultOutputDir;
    task.error = null;
  } catch (error) {
    setTaskError(error);
  }
}

async function handleClearDefaultDirectory() {
  try {
    const updated = await saveDefaultOutputDir(null);
    settings.defaultOutputDir = updated.defaultOutputDir;
    task.error = null;
  } catch (error) {
    setTaskError(error);
  }
}

function handleRemove(id: string) {
  if (task.isRunning) {
    return;
  }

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

function openAboutDialog() {
  isAboutOpen.value = true;
}

function closeAboutDialog() {
  isAboutOpen.value = false;
}

async function openAboutLink(url: string) {
  try {
    await openExternalUrl(url);
    task.error = null;
  } catch (error) {
    setTaskError(error);
  }
}

function handleWindowKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && isAboutOpen.value) {
    closeAboutDialog();
  }
}

async function handleStart() {
  task.isRunning = true;
  task.summary = null;
  task.error = null;
  task.progressCompleted = 0;
  task.progressTotal = task.items.length;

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
    setTaskError(error);
  }
}

async function openFirstOutputDirectory() {
  const first = task.summary?.outputDirectories[0];
  if (!first) {
    return;
  }

  try {
    await revealOutput(first);
    task.error = null;
  } catch (error) {
    setTaskError(error);
  }
}

async function registerListener(register: () => Promise<() => void | Promise<void>>) {
  try {
    unlisten.push(await register());
  } catch (error) {
    setTaskError(error);
  }
}

onMounted(async () => {
  window.addEventListener("keydown", handleWindowKeydown);

  try {
    const loaded = await loadSettings();
    settings.defaultOutputDir = loaded.defaultOutputDir;
    task.error = null;
  } catch (error) {
    setTaskError(error);
  }

  await registerListener(async () =>
    listenForDragDrop((paths) => {
      isDragging.value = false;
      handleIncomingPaths(paths);
    }),
  );

  await registerListener(async () =>
    listenForFileStatus((payload) => {
      replaceTask(applyFileStatus(task, payload));
    }),
  );

  await registerListener(async () =>
    listenForTaskSummary((payload) => {
      replaceTask(applySummary(task, payload));
    }),
  );
});

onUnmounted(() => {
  window.removeEventListener("keydown", handleWindowKeydown);

  for (const dispose of unlisten) {
    void dispose();
  }
});
</script>

<template>
  <main class="page">
    <div class="backdrop backdrop--one"></div>
    <div class="backdrop backdrop--two"></div>

    <section class="hero">
      <div>
        <p class="eyebrow">File Convert Studio</p>
        <button
          type="button"
          class="hero__title-button"
          @click="openAboutDialog"
        >
          <h1>文件转换器</h1>
        </button>
      </div>

      <div>
        <span class="hero__lead">
        面向音频、视频、图片的同类批量处理工具。
      </span>
      <br>
      <span class="hero__lead">1. 拖入同类文件 2. 设置转换策略 3. 开始转换</span>
      </div>
    </section>

    <section
      v-if="isAboutOpen"
      class="about-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="about-dialog-title"
      @click.self="closeAboutDialog"
    >
      <div class="panel-shell panel-shell--soft about-dialog__panel">
        <div class="section-heading section-heading--inline">
          <div>
            <strong>关于应用</strong>
          </div>
          <button type="button" class="about-dialog__close" @click="closeAboutDialog">
            关闭
          </button>
        </div>

        <div class="about-dialog__content">
          <p>
            <strong id="about-dialog-title">File Convert Studio</strong>是一个基于 Tauri 和 Vue 构建的本地文件转换工具，面向音频、视频、图片等文件的批量转换场景。
          </p>
          <p>
            你可以将同类型文件拖入输入区域，选择目标格式和输出策略后开始执行转换。应用会在任务过程中展示每个文件的状态，并在结束后汇总成功、失败和跳过的结果。
          </p>

          <div class="about-meta">
            <div class="about-meta__item">
              <span>应用版本号</span>
              <strong>{{ APP_VERSION }}</strong>
            </div>
            <div class="about-meta__item">
              <span>作者</span>
              <strong>{{ APP_AUTHOR }}</strong>
            </div>
          </div>

          <div class="about-links">
            <button type="button" @click="openAboutLink(GITHUB_REPOSITORY_URL)">GitHub</button>
            <button type="button" @click="openAboutLink(FEEDBACK_URL)">反馈入口</button>
            <button type="button" @click="openAboutLink(CHANGELOG_URL)">更新日志</button>
          </div>
        </div>
      </div>
    </section>

    <div class="layout">
      <aside class="sidebar">
        <section class="panel-shell panel-shell--soft">
          <div class="section-heading">
            <strong>转换策略</strong>
          </div>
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
        </section>

        <section class="panel-shell panel-shell--soft">
          <div class="section-heading">
            <strong>偏好设置</strong>
          </div>
          <SettingsPanel
            :default-output-dir="settings.defaultOutputDir"
            @pick-default-directory="handlePickDefaultDirectory"
            @clear-default-directory="handleClearDefaultDirectory"
          />
        </section>
      </aside>

      <section class="content">
        <section class="panel-shell panel-shell--feature">
          <div class="section-heading section-heading--inline">
            <div>
              <span>输入区域</span>
              <!-- <strong>拖放或手动选择文件</strong> -->
            </div>
            <p>支持同一任务内的同类型文件批量处理。</p>
          </div>
          <DropZone :is-dragging="isDragging" @pick="handlePickFiles" />
        </section>

        <section v-if="notices.length > 0" class="notice-stack">
          <article
            v-for="notice in notices"
            :key="notice.text"
            class="notice"
            :class="`notice--${notice.tone}`"
          >
            {{ notice.text }}
          </article>
        </section>

        <section class="workspace-grid">
          <section class="panel-shell panel-shell--feature workspace-grid__main">
            <div class="section-heading section-heading--inline">
              <div>
                <strong>文件列表</strong>
              </div>
              <p>{{ task.items.length > 0 ? `已载入 ${task.items.length} 个文件` : "等待添加文件" }}</p>
            </div>
            <FileList :items="task.items" :is-running="task.isRunning" @remove="handleRemove" />
          </section>

          <section class="panel-shell panel-shell--soft workspace-grid__side">
            <div class="section-heading">
              <span>执行状态</span>
              <strong>{{ task.isRunning ? "正在转换" : canStart ? "准备就绪" : "等待配置" }}</strong>
            </div>

            <div class="status-board">
              <!-- <div class="status-item">
                <span>当前目标格式</span>
                <strong>{{ task.outputFormat === "" ? "未选择" : task.outputFormat }}</strong>
              </div>
              <div class="status-item">
                <span>当前输出策略</span>
                <strong>{{ task.outputStrategy ? strategyLabels[task.outputStrategy] : "未选择" }}</strong>
              </div> -->
              <div class="status-item">
                <span>整体进度</span>
                <strong>{{ progressText }}</strong>
              </div>
              <div class="status-item">
                <span>推荐动作</span>
                <strong>{{ canStart ? "可以开始转换" : "请先完成配置：设置目标格式和输出目录" }}</strong>
              </div>
            </div>
          </section>
        </section>

        <section v-if="task.summary" class="panel-shell panel-shell--result summary-card">
          <div class="section-heading section-heading--inline">
            <div>
              <strong>转换结果</strong>
            </div>
            <button type="button" class="summary-card__action" @click="openFirstOutputDirectory">
              打开输出目录
            </button>
          </div>

          <div class="summary-metrics">
            <div class="summary-metric">
              <span>总数</span>
              <strong>{{ task.summary.total }}</strong>
            </div>
            <div class="summary-metric summary-metric--success">
              <span>成功</span>
              <strong>{{ task.summary.success }}</strong>
            </div>
            <div class="summary-metric summary-metric--danger">
              <span>失败</span>
              <strong>{{ task.summary.failed }}</strong>
            </div>
            <div class="summary-metric summary-metric--muted">
              <span>跳过</span>
              <strong>{{ task.summary.skipped }}</strong>
            </div>
          </div>
        </section>
      </section>
    </div>
  </main>
</template>

<style scoped>
:global(body) {
  margin: 0;
  min-width: 320px;
  background:
    radial-gradient(circle at top, rgba(203, 213, 225, 0.45), transparent 32%),
    linear-gradient(180deg, #fffaf2 0%, #f5efe2 48%, #efe8db 100%);
  color: #241c15;
  font-family: "Segoe UI Variable Text", "Microsoft YaHei UI", "PingFang SC", "Noto Serif SC", serif;
}

:global(*) {
  box-sizing: border-box;
}

.page {
  --bg: rgba(255, 251, 245, 0.72);
  --bg-strong: rgba(255, 248, 238, 0.9);
  --line: rgba(93, 63, 36, 0.14);
  --line-strong: rgba(93, 63, 36, 0.22);
  --text: #241c15;
  --muted: #6e5a49;
  --primary: #8b5e34;
  --primary-deep: #6f451f;
  --accent: #0f766e;
  --warning: #b7791f;
  --danger: #b42318;
  --shadow: 0 22px 60px rgba(87, 57, 31, 0.12);
  position: relative;
  min-height: 100vh;
  padding: 28px;
  overflow: hidden;
}

.backdrop {
  position: absolute;
  border-radius: 999px;
  filter: blur(18px);
  opacity: 0.5;
  pointer-events: none;
}

.backdrop--one {
  top: -80px;
  right: -40px;
  width: 280px;
  height: 280px;
  background: rgba(214, 163, 101, 0.35);
}

.backdrop--two {
  left: -100px;
  bottom: 60px;
  width: 320px;
  height: 320px;
  background: rgba(52, 159, 145, 0.18);
}

.hero,
.layout {
  position: relative;
  z-index: 1;
}

.panel-shell {
  position: relative;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 28px;
  background: var(--bg);
  box-shadow: var(--shadow);
  backdrop-filter: blur(20px);
}

.panel-shell::before {
  content: "";
  position: absolute;
  inset: 0;
  background:
    linear-gradient(135deg, rgba(255, 255, 255, 0.55), transparent 40%),
    repeating-linear-gradient(
      90deg,
      rgba(111, 69, 31, 0.035) 0,
      rgba(111, 69, 31, 0.035) 1px,
      transparent 1px,
      transparent 18px
    );
  pointer-events: none;
}

.panel-shell > * {
  position: relative;
  z-index: 1;
}

.panel-shell--soft {
  background: rgba(255, 250, 244, 0.82);
}

.panel-shell--feature {
  background: linear-gradient(180deg, rgba(255, 252, 247, 0.94), rgba(249, 241, 229, 0.92));
}

.panel-shell--result {
  background: linear-gradient(180deg, rgba(244, 252, 250, 0.94), rgba(236, 247, 244, 0.92));
}

.hero {
  display: flex;
  gap: 24px;
  margin-bottom: 28px;
  /* padding: 28px; */
}

.hero__title-button {
  display: inline-flex;
  align-items: center;
  justify-content: flex-start;
  width: fit-content;
  padding: 0;
  border: 0;
  background: transparent;
  box-shadow: none;
  text-align: left;
}

.hero__title-button:hover:not(:disabled) {
  transform: none;
  box-shadow: none;
  color: #0f766e;
}

.hero__title-button:focus-visible {
  outline: none;
  border-radius: 18px;
  box-shadow: 0 0 0 4px rgba(15, 118, 110, 0.16);
}

.about-dialog {
  position: fixed;
  inset: 0;
  z-index: 20;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(36, 28, 21, 0.34);
  backdrop-filter: blur(10px);
}

.about-dialog__panel {
  width: min(680px, 100%);
}

.about-dialog__content {
  display: grid;
  gap: 14px;
  padding: 16px 22px 24px;
}

.about-dialog__content p {
  margin: 0;
  color: var(--text);
  line-height: 1.8;
}

.about-dialog__close {
  min-width: 88px;
}

.about-meta {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.about-meta__item {
  display: grid;
  gap: 8px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: 18px;
  background: rgba(255, 255, 255, 0.56);
}

.about-meta__item span {
  color: var(--muted);
  font-size: 12px;
}

.about-meta__item strong {
  font-size: 15px;
  word-break: break-word;
}

.about-links {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}

.about-links button {
  min-width: 120px;
}

.about-dialog__close:hover:not(:disabled) {
  transform: translateY(-1px);
}

.eyebrow,
.section-heading span,
.hero-badge small,
.stat-card span,
.summary-metric span,
.status-item span {
  letter-spacing: 0.12em;
  text-transform: uppercase;
}

.eyebrow {
  margin: 0 0 10px;
  color: var(--primary-deep);
  font-size: 12px;
  font-weight: 700;
}

.hero h1 {
  margin: 0;
  /* max-width: 9ch; */
  font-family: "Georgia", "Times New Roman", serif;
  /* font-size: clamp(2.4rem, 4vw, 4.6rem); */
  line-height: 0.96;
  letter-spacing: -0.04em;
}

.hero__lead {
  max-width: 62ch;
  /* margin: 18px 0 0; */
  color: var(--muted);
  font-size: 15px;
  line-height: 1.8;
}

.hero__badges {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 24px;
}

.hero-badge {
  display: grid;
  gap: 6px;
  min-width: 148px;
  padding: 14px 16px;
  border: 1px solid rgba(111, 69, 31, 0.16);
  border-radius: 18px;
  background: rgba(255, 255, 255, 0.55);
}

.hero-badge small {
  color: var(--muted);
  font-size: 11px;
}

.hero-badge strong {
  font-size: 15px;
}

.hero__stats {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
  align-content: center;
}

.stat-card {
  display: grid;
  gap: 8px;
  /* min-height: 132px; */
  padding: 18px;
  border-radius: 22px;
  border: 1px solid transparent;
}

.stat-card span {
  font-size: 11px;
  color: var(--muted);
}

.stat-card strong {
  align-self: end;
  font-family: "Georgia", "Times New Roman", serif;
  font-size: clamp(2rem, 3vw, 2.8rem);
  line-height: 1;
}

.stat-card--primary {
  background: linear-gradient(180deg, rgba(139, 94, 52, 0.14), rgba(139, 94, 52, 0.24));
  border-color: rgba(139, 94, 52, 0.18);
}

.stat-card--neutral {
  background: linear-gradient(180deg, rgba(107, 114, 128, 0.08), rgba(107, 114, 128, 0.15));
  border-color: rgba(107, 114, 128, 0.14);
}

.stat-card--warm {
  background: linear-gradient(180deg, rgba(183, 121, 31, 0.12), rgba(183, 121, 31, 0.2));
  border-color: rgba(183, 121, 31, 0.18);
}

.stat-card--success {
  background: linear-gradient(180deg, rgba(15, 118, 110, 0.12), rgba(15, 118, 110, 0.22));
  border-color: rgba(15, 118, 110, 0.18);
}

.layout {
  display: grid;
  grid-template-columns: 340px minmax(0, 1fr);
  gap: 24px;
}

.sidebar,
.content {
  display: grid;
  gap: 18px;
  align-content: start;
}

.section-heading {
  display: grid;
  gap: 6px;
  padding: 18px 22px 0;
}

.section-heading--inline {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  align-items: end;
}

.section-heading span {
  color: var(--muted);
  font-size: 11px;
  font-weight: 700;
}

.section-heading strong {
  font-family: "Georgia", "Times New Roman", serif;
  font-size: 1.35rem;
  font-weight: 700;
}

.section-heading p {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.6;
}

.notice-stack {
  display: grid;
  gap: 10px;
}

.notice {
  padding: 14px 18px;
  border-radius: 18px;
  border: 1px solid transparent;
  font-size: 14px;
  line-height: 1.6;
}

.notice--info {
  background: rgba(59, 130, 246, 0.09);
  border-color: rgba(59, 130, 246, 0.18);
  color: #1d4ed8;
}

.notice--warning {
  background: rgba(245, 158, 11, 0.12);
  border-color: rgba(180, 83, 9, 0.2);
  color: #9a3412;
}

.notice--danger {
  background: rgba(220, 38, 38, 0.08);
  border-color: rgba(220, 38, 38, 0.16);
  color: var(--danger);
}

.workspace-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(260px, 0.8fr);
  gap: 18px;
}

.status-board {
  display: grid;
  gap: 12px;
  padding: 20px 22px 22px;
}

.status-item {
  display: grid;
  gap: 8px;
  padding: 16px;
  border-radius: 18px;
  border: 1px solid var(--line);
  background: rgba(255, 255, 255, 0.52);
}

.status-item span {
  color: var(--muted);
  font-size: 11px;
  font-weight: 700;
}

.status-item strong {
  font-size: 14px;
  line-height: 1.6;
  word-break: break-word;
}

.summary-card {
  padding-bottom: 6px;
}

.summary-card__action {
  border: 0;
  border-radius: 999px;
  padding: 12px 18px;
  background: linear-gradient(135deg, #0f766e, #115e59);
  color: #f8fafc;
  font-weight: 700;
  box-shadow: 0 12px 24px rgba(15, 118, 110, 0.22);
  cursor: pointer;
}

.summary-card__action:hover {
  transform: translateY(-1px);
}

.summary-metrics {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 14px;
  padding: 18px 22px 22px;
}

.summary-metric {
  display: grid;
  gap: 10px;
  padding: 18px;
  border-radius: 20px;
  background: rgba(255, 255, 255, 0.64);
  border: 1px solid rgba(15, 118, 110, 0.12);
}

.summary-metric span {
  color: var(--muted);
  font-size: 11px;
  font-weight: 700;
}

.summary-metric strong {
  font-family: "Georgia", "Times New Roman", serif;
  font-size: 2rem;
  line-height: 1;
}

.summary-metric--success {
  background: rgba(15, 118, 110, 0.1);
}

.summary-metric--danger {
  background: rgba(220, 38, 38, 0.08);
}

.summary-metric--muted {
  background: rgba(107, 114, 128, 0.08);
}

:deep(.panel) {
  background: transparent;
  border: 0;
  border-radius: 0;
  padding: 22px;
  box-shadow: none;
}

:deep(h2) {
  margin: 0;
  font-family: "Georgia", "Times New Roman", serif;
  font-size: 1.2rem;
}

:deep(p) {
  color: var(--muted);
}

:deep(button),
:deep(select) {
  transition:
    transform 180ms ease,
    box-shadow 180ms ease,
    border-color 180ms ease,
    background-color 180ms ease;
}

:deep(button) {
  border: 1px solid rgba(111, 69, 31, 0.16);
  border-radius: 14px;
  padding: 12px 16px;
  background: rgba(255, 255, 255, 0.82);
  color: var(--text);
  font-weight: 700;
  cursor: pointer;
}

:deep(button:hover:not(:disabled)) {
  transform: translateY(-1px);
  box-shadow: 0 10px 18px rgba(87, 57, 31, 0.12);
}

:deep(button:disabled) {
  opacity: 0.55;
  cursor: not-allowed;
}

:deep(select) {
  min-height: 46px;
  border: 1px solid var(--line-strong);
  border-radius: 14px;
  padding: 0 14px;
  background: rgba(255, 255, 255, 0.88);
  color: var(--text);
}

:deep(select:focus),
:deep(button:focus-visible) {
  outline: none;
  border-color: rgba(15, 118, 110, 0.45);
  box-shadow: 0 0 0 4px rgba(15, 118, 110, 0.12);
}

:deep(.actions) {
  flex-wrap: wrap;
}

:deep(.drop-zone) {
  min-height: 220px;
  border: 1.5px dashed rgba(111, 69, 31, 0.26);
  border-radius: 24px;
  background:
    radial-gradient(circle at top, rgba(255, 255, 255, 0.85), transparent 52%),
    linear-gradient(135deg, rgba(255, 250, 244, 0.98), rgba(244, 233, 214, 0.94));
  color: var(--text);
  gap: 12px;
  padding: 28px;
  text-align: center;
}

:deep(.drop-zone strong) {
  font-family: "Georgia", "Times New Roman", serif;
  font-size: 1.6rem;
  font-weight: 700;
}

:deep(.drop-zone span) {
  max-width: 28ch;
  color: var(--muted);
  line-height: 1.7;
}

:deep(.drop-zone--active) {
  transform: scale(1.01);
  border-color: rgba(15, 118, 110, 0.42);
  background:
    radial-gradient(circle at top, rgba(255, 255, 255, 0.92), transparent 48%),
    linear-gradient(135deg, rgba(233, 250, 247, 0.98), rgba(223, 244, 239, 0.94));
}

:deep(.file-list) {
  gap: 14px;
}

:deep(.file-row) {
  align-items: start;
  padding: 16px;
  border: 1px solid rgba(111, 69, 31, 0.12);
  border-radius: 20px;
  background: rgba(255, 255, 255, 0.7);
}

:deep(.file-row strong) {
  display: inline-block;
  margin-bottom: 6px;
  color: var(--text);
  font-size: 15px;
}

:deep(.meta) {
  color: var(--muted);
  line-height: 1.6;
}

:deep(.field) {
  gap: 10px;
}

:deep(.field > span) {
  font-size: 13px;
  color: var(--muted);
}

:deep(small) {
  color: var(--muted);
  line-height: 1.6;
}

@media (max-width: 1100px) {
  .hero,
  .layout,
  .workspace-grid {
    grid-template-columns: 1fr;
  }

  .hero__stats,
  .summary-metrics,
  .about-meta {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 720px) {
  .page {
    padding: 18px;
  }

  .hero,
  .panel-shell {
    border-radius: 22px;
  }

  .hero {
    padding: 20px;
  }

  .section-heading,
  .status-board,
  .summary-metrics,
  .about-dialog__content,
  :deep(.panel) {
    padding-left: 16px;
    padding-right: 16px;
  }

  .section-heading--inline {
    flex-direction: column;
    align-items: start;
  }

  .hero__stats,
  .summary-metrics,
  .about-meta {
    grid-template-columns: 1fr;
  }

  :deep(.file-row) {
    flex-direction: column;
  }

  :deep(.drop-zone) {
    min-height: 180px;
  }
}
</style>

