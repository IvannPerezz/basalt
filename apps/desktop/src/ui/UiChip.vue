<script setup lang="ts">
import { Check } from '@lucide/vue'
import { nextTick, useTemplateRef, watch } from 'vue'

import { FlipGroup, motionOf, vPress } from '../motion'

/** Filter that can be on or off. */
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
  <button
    v-press
    type="button"
    class="chip"
    :class="{ on: model }"
    :aria-pressed="model"
    @click="model = !model"
  >
    <FlipGroup class="flex items-center gap-1.5">
      <span v-if="model" ref="check"><Check :size="14" :stroke-width="3" /></span>
      <span><slot /></span>
    </FlipGroup>
  </button>
</template>

<style scoped>
.chip {
  height: 30px;
  border-radius: var(--r-pill);
  padding: 0 12px;
  background: var(--plain);
  box-shadow: inset 0 0 0 1px var(--plain-line);
  color: var(--text);
  font-weight: 600;
  transition:
    background-color 0.15s,
    color 0.15s;
}
.chip:hover {
  background: var(--plain-hover);
}
.chip.on {
  background: color-mix(in srgb, var(--accent) 20%, transparent);
  box-shadow: inset 0 0 0 1px var(--accent-text);
  color: var(--accent-text);
}

:global([data-design='basalt'] .chip.on) {
  background: var(--accent);
  box-shadow: none;
  color: var(--on-accent);
}
</style>
