<script setup lang="ts">
import { Download, LoaderCircle, Play, Square } from '@lucide/vue'
import { computed, nextTick, onMounted, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { motionOf, vPress } from '../motion'

export type PlayState = 'install' | 'installing' | 'play' | 'starting' | 'running'

/** One pill for the whole life of an instance. It changes its width and content without jumps. */
const { state, progress = 0 } = defineProps<{ state: PlayState; progress?: number }>()
const emit = defineEmits<{ install: []; play: []; stop: [] }>()
const { t } = useI18n()

/** Room for the widest text. The visible part is cut out of it. */
const ROOM = 360

const button = useTemplateRef('button')
const shape = useTemplateRef('shape')
const fill = useTemplateRef('fill')
const content = useTemplateRef('content')
let reached = 0

const view = computed(() => {
  const percent = Math.round(progress * 100)
  return {
    install: { icon: Download, text: t('play.install') },
    installing: { icon: LoaderCircle, text: t('play.installing', { percent }) },
    play: { icon: Play, text: t('play.play') },
    starting: { icon: LoaderCircle, text: t('play.starting') },
    running: { icon: Square, text: t('play.stop') },
  }[state]
})

function resize(animate: boolean): void {
  if (!button.value || !shape.value) return
  const cut = { clipRight: ROOM - button.value.offsetWidth }
  if (animate) void motionOf(shape.value).to(cut, state === 'play' ? 'bouncy' : 'ui')
  else motionOf(shape.value).set(cut)
}

function advance(animate: boolean): void {
  if (!button.value || !fill.value) return
  // It never goes back.
  reached = state === 'installing' ? Math.max(reached, progress) : 0
  const scaleX = (reached * button.value.offsetWidth) / ROOM
  if (animate) void motionOf(fill.value).to({ scaleX }, 'ui')
  else motionOf(fill.value).set({ scaleX })
}

onMounted(() => {
  resize(false)
  advance(false)
})
watch(
  () => state,
  async () => {
    await nextTick()
    resize(true)
    advance(false)
    if (!content.value) return
    motionOf(content.value).set({ y: 10, opacity: 0 })
    void motionOf(content.value).to({ y: 0, opacity: 1 }, 'ui')
  },
)
watch(
  () => progress,
  () => advance(true),
)

function click(): void {
  if (state === 'install') emit('install')
  else if (state === 'play') emit('play')
  else if (state === 'running') emit('stop')
}
</script>

<template>
  <button
    ref="button"
    v-press
    type="button"
    class="play"
    :class="state"
    :aria-disabled="state === 'installing' || state === 'starting'"
    @click="click"
  >
    <span ref="shape" class="shape" :style="{ width: `${ROOM}px` }">
      <span ref="fill" class="fill" />
    </span>
    <span ref="content" class="content">
      <component
        :is="view.icon"
        :size="18"
        :fill="state === 'play' || state === 'running' ? 'currentColor' : 'none'"
        :class="{ 'animate-spin': view.icon === LoaderCircle }"
      />
      {{ view.text }}
    </span>
  </button>
</template>

<style scoped>
.play {
  position: relative;
  height: 40px;
  flex: none;
  border-radius: var(--r-pill);
  padding: 0 20px 0 16px;
  color: var(--on-accent);
  font-weight: 700;
  white-space: nowrap;
}
.shape {
  position: absolute;
  inset: 0 auto 0 0;
  background: var(--accent);
  pointer-events: none;
  transition: background-color 0.2s;
}
.play:hover .shape {
  filter: brightness(1.08);
}
.fill {
  position: absolute;
  inset: 0;
  background: color-mix(in srgb, var(--accent) 45%, transparent);
  transform-origin: left;
}
.content {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  font-variant-numeric: tabular-nums;
}
.installing,
.starting {
  color: var(--text-strong);
}
.installing .shape,
.starting .shape {
  background: var(--surface-4);
}
.installing {
  min-width: 150px;
}
.running {
  color: #fff;
}
.running .shape {
  background: var(--danger);
}

/* Basalt: the main action is slanted too. */
:global([data-design='basalt'] .play) {
  border-radius: var(--r-button);
  font-weight: 800;
}
:global([data-design='basalt'] .play .shape) {
  --clip-round: 7px;
  transform: skewX(var(--slant));
}
:global([data-design='basalt'] .play:not(.installing, .starting, .running) .shape) {
  background: var(--slab);
}
</style>
