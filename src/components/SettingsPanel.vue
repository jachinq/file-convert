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
    <!-- <h2>设置</h2> -->
    <span>默认输出目录：<span style="font-size: 12px;">{{ defaultOutputDir ?? "尚未配置" }}</span></span>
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
  justify-content: end;
}
</style>
