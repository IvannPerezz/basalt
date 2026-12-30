<script setup lang="ts">
import type { Component } from 'vue'

/** Empty, failed or offline screen. The slot is for what can be done about it. */
defineProps<{
  icon: Component
  title: string
  text: string
  alert?: boolean
  /** In the middle of a box that has its own height, not at its top. */
  fill?: boolean
}>()
</script>

<template>
  <div class="grid justify-items-center gap-1 p-6 text-center" :class="{ 'min-h-full content-center': fill }" :role="alert ? 'alert' : undefined">
    <component :is="icon" :size="30" class="mb-2 text-soft" />
    <h3 class="text-base">{{ title }}</h3>
    <p class="max-w-72 text-soft">{{ text }}</p>
    <div class="mt-3 empty:hidden"><slot /></div>
  </div>
</template>
