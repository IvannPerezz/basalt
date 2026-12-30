<script setup lang="ts">
import type { Platform } from './platforms'

/** Something where a project works, with its icon and its color. */
defineProps<{ platform: Platform }>()
</script>

<template>
  <span class="platform" :class="{ tinted: platform.hue !== undefined }" :style="{ '--hue': platform.hue }">
    <component :is="platform.icon" :size="13" aria-hidden="true" /> {{ platform.name }}
  </span>
</template>

<style scoped>
.platform {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  font-size: 12px;
  font-weight: 600;
}
.tinted {
  color: oklch(0.82 0.1 var(--hue));
}
:global([data-theme='light'] .platform.tinted) {
  color: oklch(0.42 0.12 var(--hue));
}
</style>
