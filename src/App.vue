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
  try {
    const loaded = await loadSettings();
    settings.defaultOutputDir = loaded.defaultOutputDir;
    task.error = null;
  } catch (error) {
    setTaskError(error);
  }

  await registerListener(async () => listenForDragDrop((paths) => {
    isDragging.value = false;
    handleIncomingPaths(paths);
  }));

  await registerListener(async () => listenForFileStatus((payload) => {
    replaceTask(applyFileStatus(task, payload));
  }));

  await registerListener(async () => listenForTaskSummary((payload) => {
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

        <FileList :items="task.items" :is-running="task.isRunning" @remove="handleRemove" />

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
