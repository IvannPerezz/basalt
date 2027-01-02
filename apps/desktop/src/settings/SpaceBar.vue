<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'

/** How the space of the data is shared out. The names and sizes are below, not only the colors. */
const { parts } = defineProps<{ parts: { name: 'instances' | 'game' | 'java' | 'cache' | 'unused'; size: number }[] }>()
const { t } = useI18n()
const { bytes } = useFormat()
const total = computed(() => parts.reduce((sum, { size }) => sum + size, 0))
</script>

<template>
  <section class="grid gap-4">
    <div class="flex items-baseline justify-between gap-4">
      <h2 class="text-base font-semibold">{{ t('storage.space') }}</h2>
      <span class="font-semibold text-strong tabular-nums">{{ bytes(total) }}</span>
    </div>
    <div class="bar" aria-hidden="true">
      <span v-for="{ name, size } in parts" :key="name" :class="name" :style="{ flexGrow: total ? size / total : 0 }" />
    </div>
    <ul class="flex flex-wrap gap-x-6 gap-y-3">
      <li v-for="{ name, size } in parts" :key="name" class="flex items-center gap-2">
        <span class="dot" :class="name" aria-hidden="true" />
        {{ t(`storage.part.${name}`) }}
        <span class="font-semibold text-strong tabular-nums">{{ bytes(size) }}</span>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.bar {
  display: flex;
  overflow: hidden;
  height: 14px;
  gap: 2px;
  border-radius: var(--r-pill);
  background: var(--plain);
}
.bar span {
  min-width: 0;
  flex-basis: 0;
  transition: flex-grow 0.5s cubic-bezier(0.2, 0.8, 0.2, 1);
}
.dot {
  width: 10px;
  height: 10px;
  flex: none;
  border-radius: 50%;
}
.instances {
  background: var(--accent);
}
.game {
  background: #5b93f5;
}
.java {
  background: #35b383;
}
.cache {
  background: #b287f0;
}
.unused {
  background: var(--text-soft);
}
@media (prefers-reduced-motion: reduce) {
  .bar span {
    transition: none;
  }
}
</style>
