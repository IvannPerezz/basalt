<script setup lang="ts">
import { ArrowLeftRight } from '@lucide/vue'
import { computed, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { vPress } from '../motion'
import ColorPicker from '../ui/ColorPicker.vue'
import UiButton from '../ui/UiButton.vue'
import UiTabs from '../ui/UiTabs.vue'
import { GRADIENTS, SOLID } from './backgrounds'
import { background, type Recipe } from './recipe'

type Colors = Recipe['colors']
/** `content` is what goes over the background. */
const { content } = defineProps<{ content: string }>()
const colors = defineModel<Colors>('colors', { required: true })
const angle = defineModel<number>('angle', { required: true })
const { t } = useI18n()

const fills = computed(() => (['solid', 'gradient'] as const).map((value) => ({ value, label: t(`icon.${value}`) })))
/** The second color comes back if the gradient does. */
let second = '#c2410c'
const fill = computed({
  get: () => (colors.value.length === 2 ? 'gradient' : 'solid'),
  set: (value: 'solid' | 'gradient') => {
    if (colors.value[1]) second = colors.value[1]
    colors.value = value === 'solid' ? [colors.value[0]] : [colors.value[0], second]
    chosen.value = 0
  },
})
/** Color of the gradient that is being changed. */
const chosen = ref<0 | 1>(0)
const color = computed({
  get: () => (chosen.value && colors.value[1]) || colors.value[0],
  set: (value: string) => {
    const [first, last] = colors.value
    if (!last) colors.value = [value]
    else colors.value = chosen.value ? [first, value] : [value, last]
  },
})
function swap(): void {
  const [first, last] = colors.value
  if (last) colors.value = [last, first]
}

const ready = computed<Colors[]>(() => (fill.value === 'solid' ? SOLID.map((one): Colors => [one]) : GRADIENTS))
const same = (one: Colors): boolean => one.join() === colors.value.join()

const dial = useTemplateRef('dial')
function turn(event: PointerEvent): void {
  if (!dial.value) return
  if (event.type === 'pointerdown') dial.value.setPointerCapture(event.pointerId)
  else if (!dial.value.hasPointerCapture(event.pointerId)) return
  const { left, top, width, height } = dial.value.getBoundingClientRect()
  const [x, y] = [event.clientX - left - width / 2, event.clientY - top - height / 2]
  // The same steps as with the keyboard, so straight lines are easy.
  if (Math.hypot(x, y) > 4) angle.value = (Math.round((Math.atan2(x, -y) * 180) / Math.PI / 15) * 15 + 360) % 360
}
function step(event: KeyboardEvent): void {
  const way = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[event.key]
  if (!way) return
  event.preventDefault()
  angle.value = (angle.value + way * 15 + 360) % 360
}
</script>

<template>
  <div class="grid content-start gap-4">
    <UiTabs v-model="fill" :options="fills" :label="t('icon.background')" role="radiogroup" class="justify-self-start" />
    <div v-if="fill === 'gradient'" class="flex items-center gap-3">
      <div class="bar" :style="{ background: background({ colors, angle: 90 }) }">
        <button
          v-for="index in [0, 1] as const"
          :key="index"
          v-press
          type="button"
          class="stop"
          :class="{ on: chosen === index }"
          :style="{ background: colors[index] }"
          :aria-label="t(index ? 'icon.second' : 'icon.first')"
          :title="t(index ? 'icon.second' : 'icon.first')"
          :aria-pressed="chosen === index"
          @click="chosen = index"
        />
      </div>
      <UiButton icon :aria-label="t('icon.swap')" :title="t('icon.swap')" @click="swap"><ArrowLeftRight /></UiButton>
      <div
        ref="dial"
        class="dial"
        role="slider"
        tabindex="0"
        :aria-label="t('icon.turn')"
        :title="t('icon.turn')"
        aria-valuemin="0"
        aria-valuemax="345"
        :aria-valuenow="angle"
        :aria-valuetext="`${angle}°`"
        @pointerdown="turn"
        @pointermove="turn"
        @keydown="step"
      >
        <span :style="{ transform: `rotate(${angle}deg)` }" />
      </div>
    </div>
    <div class="grid grid-cols-2 items-start gap-5">
      <ColorPicker v-model="color" />
      <div class="grid grid-cols-4 gap-2.5">
        <button
          v-for="one in ready"
          :key="one.join()"
          v-press
          type="button"
          class="ready"
          :class="{ on: same(one) }"
          :style="{ background: background({ colors: one, angle }) }"
          :aria-label="one.join(', ')"
          :aria-pressed="same(one)"
          @click="colors = [...one]"
        >
          <img v-if="content" :src="content" alt="" draggable="false">
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  height: 44px;
  flex: 1;
  align-items: center;
  justify-content: space-between;
  border-radius: 22px;
  padding: 0 6px;
  box-shadow: inset 0 0 0 1px var(--plain-line);
}
.stop {
  width: 32px;
  height: 32px;
  border: 3px solid rgb(255 255 255 / 0.65);
  border-radius: 50%;
  box-shadow: 0 1px 5px rgb(0 0 0 / 0.45);
  transition:
    border-color 0.15s,
    box-shadow 0.15s;
}
.stop.on {
  border-color: #fff;
  box-shadow:
    0 0 0 3px var(--accent),
    0 1px 5px rgb(0 0 0 / 0.45);
}
.dial {
  position: relative;
  width: 44px;
  height: 44px;
  flex: none;
  border-radius: 50%;
  background: var(--plain);
  box-shadow: inset 0 0 0 1px var(--plain-line);
  cursor: grab;
  touch-action: none;
}
.dial:active {
  cursor: grabbing;
}
.dial span {
  position: absolute;
  inset: 5px;
  pointer-events: none;
}
.dial span::before {
  position: absolute;
  top: 0;
  left: 50%;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--accent);
  content: '';
  transform: translateX(-50%);
}
.dial span::after {
  position: absolute;
  top: 12px;
  left: 50%;
  width: 2px;
  height: 8px;
  border-radius: 1px;
  background: var(--text-soft);
  content: '';
  transform: translateX(-50%);
}
.ready {
  overflow: hidden;
  aspect-ratio: 1;
  border-radius: 24%;
  box-shadow: inset 0 0 0 1px var(--plain-line);
}
.ready.on {
  outline: 2px solid var(--text-strong);
  outline-offset: 2px;
}
.ready img {
  width: 100%;
  height: 100%;
}
</style>
