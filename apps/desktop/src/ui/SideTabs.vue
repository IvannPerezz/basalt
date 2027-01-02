<script setup lang="ts" generic="T extends string">
import { nextTick, useTemplateRef, type Component } from 'vue'

import SlideMark from './SlideMark.vue'

/** Sections in a column, each one with its icon. Those of a group go under its name. */
const { options } = defineProps<{ options: readonly { value: T; label: string; icon: Component; group?: string }[]; label: string }>()
const model = defineModel<T>({ required: true })
const buttons = useTemplateRef<HTMLButtonElement[]>('buttons')

async function move(event: KeyboardEvent): Promise<void> {
  const now = options.findIndex((option) => option.value === model.value)
  const next = { ArrowDown: now + 1, ArrowUp: now - 1, Home: 0, End: options.length - 1 }[event.key]
  if (next === undefined) return
  event.preventDefault()
  const index = (next + options.length) % options.length
  const option = options[index]
  if (!option) return
  model.value = option.value
  await nextTick()
  buttons.value?.[index]?.focus()
}
</script>

<template>
  <div class="relative grid content-start gap-1" role="tablist" aria-orientation="vertical" :aria-label="label" @keydown="move">
    <SlideMark />
    <template v-for="(option, i) in options" :key="option.value">
      <h3 v-if="option.group && option.group !== options[i - 1]?.group" class="group" role="presentation">{{ option.group }}</h3>
      <button
        ref="buttons"
        type="button"
        role="tab"
        class="side-tab"
        :class="{ on: option.value === model }"
        :aria-selected="option.value === model"
        :tabindex="option.value === model ? 0 : -1"
        @click="model = option.value"
      >
        <component :is="option.icon" :size="18" /> {{ option.label }}
      </button>
    </template>
  </div>
</template>

<style scoped>
.group {
  margin: 14px 0 2px;
  padding: 0 14px;
  color: var(--text-soft);
  font-size: 12px;
  font-weight: 600;
}
.group:nth-child(2) {
  margin-top: 0;
}
</style>
