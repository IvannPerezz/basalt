<script setup lang="ts">
import type { Component } from 'vue'

/** A world or a server: its picture, its name, what is known about it and what can be done. */
defineProps<{ icon?: string | null | undefined; fallback: Component; title: string }>()
</script>

<template>
  <li class="place">
    <img v-if="icon" :src="icon" alt="" class="picture">
    <span v-else class="picture none"><component :is="fallback" :size="22" /></span>
    <div class="min-w-0 flex-1">
      <p class="truncate font-semibold text-strong">{{ title }}</p>
      <div class="truncate text-xs text-soft"><slot /></div>
    </div>
    <div class="flex flex-none items-center gap-1.5"><slot name="actions" /></div>
  </li>
</template>

<style scoped>
.place {
  display: flex;
  min-height: 68px;
  align-items: center;
  gap: 14px;
  padding: 10px 14px;
}
.place:hover {
  background: var(--plain);
}
.picture {
  width: 48px;
  height: 48px;
  flex: none;
  border-radius: var(--r-item);
  image-rendering: pixelated;
}
.none {
  display: grid;
  background: var(--plain);
  color: var(--text-soft);
  place-items: center;
}
</style>
