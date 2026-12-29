<script setup lang="ts" generic="T extends string">
import { nextTick, onBeforeUnmount, onMounted, useTemplateRef, watch, type Component } from 'vue'

import { motionOf } from '../motion'

/** Tabs or a segmented control: one pill slides to the chosen option. */
const {
  options,
  role = 'tablist',
  tiles = false,
} = defineProps<{
  /** With an icon, the label is only read aloud and shown as a tooltip. */
  options: readonly { value: T; label: string; icon?: Component }[]
  label: string
  role?: 'tablist' | 'radiogroup'
  /** Separate blocks that share the whole width. */
  tiles?: boolean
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
  <div ref="track" class="track" :class="[role, { tiles }]" :role :aria-label="label" @keydown="move">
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
      :aria-label="option.icon ? option.label : undefined"
      :title="option.icon ? option.label : undefined"
      :class="{ on: option.value === model }"
      @click="model = option.value"
    >
      <component :is="option.icon" v-if="option.icon" :size="17" />
      <template v-else>{{ option.label }}</template>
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

.track.tiles {
  display: grid;
  width: 100%;
  grid-auto-columns: minmax(0, 1fr);
  grid-auto-flow: column;
  gap: 6px;
  padding: 0;
  background: none;
}
.track.tiles .pill {
  --clip-inset: 0px;
  --clip-round: var(--r-area);
}
.track.tiles button {
  height: 48px;
  border-radius: var(--r-area);
  padding: 0 4px;
}
:global([data-design='glass'] .track.tiles button:not(.on)) {
  background: var(--plain);
}

/* Basalt: the chosen option is a slanted slab. The slant always means "you are here". */
:global([data-design='basalt'] .track) {
  isolation: isolate;
  padding: 0;
  background: none;
}
:global([data-design='basalt'] .track.radiogroup) {
  gap: 4px;
}
:global([data-design='basalt'] .track .pill) {
  --clip-inset: 0px;
  --clip-round: 6px;
  background: var(--slab);
  transform: skewX(var(--slant));
}
:global([data-design='basalt'] .track button) {
  height: 34px;
  padding: 0 16px;
}
:global([data-design='basalt'] .track.radiogroup button::before) {
  position: absolute;
  z-index: -1;
  inset: 0;
  border-radius: 6px;
  background: var(--surface-3);
  content: '';
  transform: skewX(var(--slant));
  transition: background-color 0.15s;
}
:global([data-design='basalt'] .track.radiogroup button:hover::before) {
  background: var(--surface-4);
}
:global([data-design='basalt'] .track button.on) {
  color: var(--on-accent);
}
</style>
