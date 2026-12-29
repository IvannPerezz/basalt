<script setup lang="ts" generic="T extends string">
import { nextTick, onBeforeUnmount, onMounted, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/** Tabs or a segmented control: one pill slides to the chosen option. */
const { options, role = 'tablist' } = defineProps<{
  options: readonly { value: T; label: string }[]
  label: string
  role?: 'tablist' | 'radiogroup'
}>()
const model = defineModel<T>({ required: true })

const track = useTemplateRef('track')
const pill = useTemplateRef('pill')
const buttons = useTemplateRef<HTMLButtonElement[]>('buttons')

function place(animate: boolean): void {
  const index = options.findIndex((option) => option.value === model.value)
  const button = buttons.value?.[index]
  if (!button || !track.value || !pill.value) return
  const edges = {
    clipLeft: button.offsetLeft,
    clipRight: track.value.clientWidth - button.offsetLeft - button.offsetWidth,
  }
  const motion = motionOf(pill.value)
  if (animate) void motion.to(edges, 'bouncy')
  else motion.set(edges)
}

watch(model, () => place(true), { flush: 'post' })
const sizes = new ResizeObserver(() => place(false))
onMounted(() => {
  place(false)
  if (track.value) sizes.observe(track.value)
})
onBeforeUnmount(() => sizes.disconnect())

async function move(event: KeyboardEvent): Promise<void> {
  const last = options.length - 1
  const now = options.findIndex((option) => option.value === model.value)
  const next = { ArrowRight: now + 1, ArrowLeft: now - 1, Home: 0, End: last }[event.key]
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
  <div ref="track" class="track" :class="role" :role :aria-label="label" @keydown="move">
    <span ref="pill" class="pill" />
    <button
      v-for="option in options"
      :key="option.value"
      ref="buttons"
      type="button"
      :role="role === 'tablist' ? 'tab' : 'radio'"
      :aria-selected="role === 'tablist' ? option.value === model : undefined"
      :aria-checked="role === 'radiogroup' ? option.value === model : undefined"
      :tabindex="option.value === model ? 0 : -1"
      :class="{ on: option.value === model }"
      @click="model = option.value"
    >
      {{ option.label }}
    </button>
  </div>
</template>

<style scoped>
.track {
  position: relative;
  display: inline-flex;
  max-width: 100%;
  border-radius: var(--r-pill);
  padding: 3px;
  background: var(--plain);
}
.pill {
  --clip-inset: 3px;
  position: absolute;
  inset: 0;
  background: var(--text-strong);
}
.track button {
  position: relative;
  height: 30px;
  border-radius: var(--r-pill);
  padding: 0 14px;
  color: var(--text);
  font-weight: 600;
  white-space: nowrap;
  transition: color 0.2s;
}
.track button:hover {
  color: var(--text-strong);
}
.track button.on {
  color: var(--surface-1);
}

/* Basalt: raised pills. Those of the options live in a groove. */
:global([data-design='basalt'] .track.tablist) {
  padding: 0;
  background: none;
}
:global([data-design='basalt'] .track.radiogroup) {
  box-shadow: inset 0 2px 0 var(--edge-dark);
}
:global([data-design='basalt'] .track .pill) {
  background: var(--surface-5);
}
:global([data-design='basalt'] .track.tablist .pill) {
  --clip-inset: 0px;
  background: var(--accent);
  box-shadow:
    inset 0 -4px 0 var(--edge-dark),
    inset 0 1px 0 var(--edge-light);
}
:global([data-design='basalt'] .track.tablist button) {
  height: 36px;
  padding: 0 16px 2px;
}
:global([data-design='basalt'] .track button.on) {
  color: var(--text-strong);
}
:global([data-design='basalt'] .track.tablist button.on) {
  color: var(--on-accent);
}
</style>
