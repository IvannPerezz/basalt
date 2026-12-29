<script setup lang="ts">
import { onMounted, ref, useTemplateRef, watch } from 'vue'

import { motionOf, project, trackVelocity } from '../motion'

defineProps<{ label: string; disabled?: boolean }>()
const model = defineModel<boolean>({ required: true })

const WIDTH = 44
const KNOB = 18
const STRETCH = 6
const GAP = 3
const TRAVEL = WIDTH - KNOB - GAP * 2

const knob = useTemplateRef('knob')
const held = ref(false)

/** Edges of the knob at `position`, from 0 to `TRAVEL`, stretched towards where it will go. */
function edges(position: number, stretch = 0) {
  const toRight = position < TRAVEL / 2
  const left = GAP + position - (toRight ? 0 : stretch)
  const right = GAP + position + KNOB + (toRight ? stretch : 0)
  return { clipLeft: left, clipRight: WIDTH - right }
}
const rest = () => (model.value ? TRAVEL : 0)

onMounted(() => knob.value && motionOf(knob.value).set(edges(rest())))
watch(model, () => knob.value && void motionOf(knob.value).to(edges(rest()), 'bouncy'))

function press(event: PointerEvent): void {
  const button = event.currentTarget as HTMLElement
  if (event.button !== 0 || !knob.value) return
  button.setPointerCapture(event.pointerId)
  const motion = motionOf(knob.value)
  const speed = trackVelocity()
  const start = event.clientX
  const origin = rest()
  const controller = new AbortController()
  const { signal } = controller
  let position = origin
  let dragged = false
  held.value = true
  speed.add(event)
  void motion.to(edges(origin, STRETCH), 'down')

  button.addEventListener(
    'pointermove',
    (move) => {
      speed.add(move)
      dragged ||= Math.abs(move.clientX - start) > 4
      if (!dragged) return
      position = Math.min(Math.max(origin + move.clientX - start, 0), TRAVEL)
      motion.set(edges(position, STRETCH))
    },
    { signal },
  )
  const finish = (cancelled: boolean) => (end: PointerEvent) => {
    controller.abort()
    held.value = false
    const inside = button.contains(document.elementFromPoint(end.clientX, end.clientY))
    if (!cancelled) {
      const landing = position + project(speed.read(end.timeStamp).x, 0.98)
      if (dragged) model.value = landing > TRAVEL / 2
      else if (inside) model.value = !model.value
    }
    void motion.to(edges(rest()), 'bouncy')
  }
  button.addEventListener('pointerup', finish(false), { signal })
  button.addEventListener('pointercancel', finish(true), { signal })
}

/** The pointer is handled above. This is for the keyboard and assistive tools. */
function click(event: MouseEvent): void {
  if (event.detail === 0) model.value = !model.value
}
</script>

<template>
  <button
    type="button"
    role="switch"
    class="switch"
    :class="{ on: model, held }"
    :aria-checked="model"
    :aria-label="label"
    :disabled
    @pointerdown="press"
    @click="click"
  >
    <span ref="knob" class="knob" />
  </button>
</template>

<style scoped>
.switch {
  position: relative;
  width: 44px;
  height: 24px;
  flex: none;
  border-radius: var(--r-pill);
  background: var(--surface-5);
  box-shadow: inset 0 0 0 1px var(--plain-line);
  touch-action: none;
  transition: background-color 0.2s;
}
.switch.on {
  background: var(--accent);
}
.switch:disabled {
  opacity: 0.45;
}
.knob {
  --clip-inset: 3px;
  position: absolute;
  inset: 0;
  background: var(--knob);
}
</style>
