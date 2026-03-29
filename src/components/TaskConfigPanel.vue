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
  setStrategy: [value: OutputStrategy | null];
  pickTaskDirectory: [];
  start: [];
  clear: [];
}>();

function handleStrategyChange(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  emit("setStrategy", value === "" ? null : (value as OutputStrategy));
}
</script>

<template>
  <section class="panel">
    <!-- <h2>转换配置</h2> -->
    <span>当前类型：<strong>{{ kind ?? "未识别" }}</strong></span>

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
        @change="handleStrategyChange"
      >
        <!-- <option value="">请选择</option> -->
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
  justify-content: end;
}
</style>
