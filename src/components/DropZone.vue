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
