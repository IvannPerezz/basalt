<script setup lang="ts">
import { FileDown } from '@lucide/vue'
import type { Component } from 'vue'

/** Covers its positioned parent while files are over the window. */
const { icon = FileDown } = defineProps<{ text: string; icon?: Component }>()
</script>

<template>
  <div class="drop"><component :is="icon" :size="34" /> {{ text }}</div>
</template>

<style scoped>
.drop {
  position: absolute;
  z-index: 5;
  inset: 0;
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 10px;
  border: 2px dashed var(--accent-text);
  border-radius: var(--r-card);
  background: color-mix(in srgb, var(--surface-1) 82%, transparent);
  color: var(--text-strong);
  font-size: 16px;
  font-weight: 700;
  pointer-events: none;
}
</style>
