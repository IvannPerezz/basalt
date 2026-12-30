<script setup lang="ts">
import { Check } from '@lucide/vue'
import { nextTick, useTemplateRef, watch, type Component } from 'vue'

import { motionOf, vPress } from '../motion'

/** One filter of a list: pressing it turns it on and off. */
defineProps<{ label: string; icon?: Component | undefined }>()
const model = defineModel<boolean>({ required: true })
const check = useTemplateRef('check')

watch(model, async (on) => {
  await nextTick()
  if (!on || !check.value) return
  motionOf(check.value).set({ scale: 0.3 })
  void motionOf(check.value).to({ scale: 1 }, 'bouncy')
})
</script>

<template>
  <button v-press type="button" class="row" :class="{ on: model }" :aria-pressed="model" @click="model = !model">
    <component :is="icon" v-if="icon" :size="15" class="flex-none" aria-hidden="true" />
    <span class="min-w-0 truncate">{{ label }}</span>
    <span v-if="model" ref="check" class="ml-auto flex-none"><Check :size="15" :stroke-width="3" /></span>
  </button>
</template>

<style scoped>
.row {
  display: flex;
  width: 100%;
  height: 30px;
  align-items: center;
  gap: 8px;
  border-radius: var(--r-pill);
  padding: 0 11px;
  font-weight: 600;
  text-align: left;
  transition:
    background-color 0.15s,
    color 0.15s;
}
.row:hover {
  background: var(--plain);
  color: var(--text-strong);
}
.row.on {
  background: color-mix(in srgb, var(--accent) 20%, transparent);
  color: var(--accent-text);
}
:global([data-design='basalt'] button.row) {
  border-radius: var(--r-button);
}
:global([data-design='basalt'] button.row.on) {
  background: var(--accent);
  color: var(--on-accent);
}
</style>
