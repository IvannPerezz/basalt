<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { readHex, toHex, toHsv, type Hsv } from './color'

const model = defineModel<string>({ required: true })
const { t } = useI18n()
// Kept apart from the color: black and white would forget the hue.
const hsv = ref<Hsv>(toHsv(model.value))
watch(model, (color) => {
  if (toHex(hsv.value) !== color) hsv.value = toHsv(color, hsv.value[0])
})
const pure = computed(() => toHex([hsv.value[0], 1, 1]))

const limit = (value: number, most = 1): number => Math.min(most, Math.max(0, value))
function change(hue: number, saturation: number, value: number): void {
  hsv.value = [limit(hue, 359.9), limit(saturation), limit(value)]
  model.value = toHex(hsv.value)
}

/** The knob never goes out of its place. */
const inside = (at: number): string => `clamp(11px, ${at * 100}%, calc(100% - 11px))`
/** Where the pointer is inside an element, from 0 to 1. */
function place(event: PointerEvent): [x: number, y: number] | null {
  const element = event.currentTarget as HTMLElement
  if (event.type === 'pointerdown') element.setPointerCapture(event.pointerId)
  else if (!element.hasPointerCapture(event.pointerId)) return null
  const { left, top, width, height } = element.getBoundingClientRect()
  return [limit((event.clientX - left) / width), limit((event.clientY - top) / height)]
}
function shade(event: PointerEvent): void {
  const at = place(event)
  if (at) change(hsv.value[0], at[0], 1 - at[1])
}
function tone(event: PointerEvent): void {
  const at = place(event)
  if (at) change(at[0] * 360, hsv.value[1], hsv.value[2])
}
function step(event: KeyboardEvent, hue: boolean): void {
  const ways: Record<string, readonly [number, number]> = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }
  const [x, y] = ways[event.key] ?? [0, 0]
  if (!x && !y) return
  event.preventDefault()
  const [h, s, v] = hsv.value
  if (hue) change(h + (x + y) * 4, s, v)
  else change(h, s + x * 0.03, v + y * 0.03)
}
function write(event: Event): void {
  const field = event.target as HTMLInputElement
  model.value = readHex(field.value) ?? model.value
  field.value = model.value
}
</script>

<template>
  <div class="grid gap-3">
    <div
      class="shades"
      role="slider"
      tabindex="0"
      :aria-label="t('color.shade')"
      :aria-valuenow="Math.round(hsv[2] * 100)"
      :aria-valuetext="model"
      :style="{ '--pure': pure }"
      @pointerdown="shade"
      @pointermove="shade"
      @keydown="step($event, false)"
    >
      <span class="knob" :style="{ left: inside(hsv[1]), top: inside(1 - hsv[2]), background: model }" />
    </div>
    <div class="flex items-center gap-3">
      <div
        class="hues"
        role="slider"
        tabindex="0"
        :aria-label="t('color.hue')"
        aria-valuemin="0"
        aria-valuemax="360"
        :aria-valuenow="Math.round(hsv[0])"
        @pointerdown="tone"
        @pointermove="tone"
        @keydown="step($event, true)"
      >
        <span class="knob" :style="{ left: inside(hsv[0] / 360), top: '50%', background: pure }" />
      </div>
      <span class="field w-28 flex-none">
        <input
          class="tabular-nums"
          :value="model"
          maxlength="9"
          :aria-label="t('color.code')"
          autocomplete="off"
          spellcheck="false"
          @change="write"
          @keydown.enter.prevent="write"
        >
      </span>
    </div>
  </div>
</template>

<style scoped>
.shades,
.hues {
  position: relative;
  cursor: pointer;
  touch-action: none;
}
.shades {
  height: 200px;
  border-radius: 16px;
  background:
    linear-gradient(to top, #000, transparent),
    linear-gradient(to right, #fff, var(--pure));
}
.hues {
  height: 16px;
  flex: 1;
  border-radius: 8px;
  background: linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
}
.knob {
  position: absolute;
  width: 22px;
  height: 22px;
  border: 3px solid #fff;
  border-radius: 50%;
  box-shadow: 0 1px 5px rgb(0 0 0 / 0.5);
  transform: translate(-50%, -50%);
  pointer-events: none;
}
</style>
