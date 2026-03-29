<script setup lang="ts">
import type { ConversionItem } from "../types/conversion";

defineProps<{
  items: ConversionItem[];
  isRunning: boolean;
}>();

const emit = defineEmits<{
  remove: [id: string];
}>();
</script>

<template>
  <section class="panel">
    <!-- <h2>文件列表</h2> -->
    <p v-if="items.length === 0">尚未添加文件</p>
    <ul v-else class="file-list">
      <li v-for="item in items" :key="item.id" class="file-row">
        <div>
          <strong>{{ item.fileName }}</strong>
          <div class="meta">{{ item.status }}<span v-if="item.message"> · {{ item.message }}</span></div>
          <div v-if="item.outputPath" class="meta">{{ item.outputPath }}</div>
        </div>
        <button type="button" :disabled="isRunning" @click="emit('remove', item.id)">移除</button>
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
