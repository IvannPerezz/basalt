<script setup lang="ts">
import { onMounted, useTemplateRef } from 'vue'

import { motionOf, project, resist, trackVelocity } from '../motion'

const area = useTemplateRef('area')
const card = useTemplateRef('card')
const MARGIN = 12

function limits() {
  const [a, c] = [area.value, card.value]
  if (!a || !c) return { x: 0, y: 0 }
  return { x: a.clientWidth - c.offsetWidth - MARGIN, y: a.clientHeight - c.offsetHeight - MARGIN }
}
onMounted(() => card.value && motionOf(card.value).set({ x: MARGIN, y: MARGIN }))

function grab(event: PointerEvent): void {
  const element = card.value
  if (!element || event.button !== 0) return
  element.setPointerCapture(event.pointerId)
  const motion = motionOf(element)
  const speed = trackVelocity()
  const max = limits()
  const start = { x: event.clientX - motion.get('x'), y: event.clientY - motion.get('y') }
  // Grabbing it in the air stops it where it is.
  motion.set({ x: motion.get('x'), y: motion.get('y') })
  void motion.to({ scale: 1.04 }, 'press')
  speed.add(event)
  const controller = new AbortController()
  const { signal } = controller
  element.addEventListener(
    'pointermove',
    (move) => {
      speed.add(move)
      motion.set({
        x: resist(move.clientX - start.x, MARGIN, max.x),
        y: resist(move.clientY - start.y, MARGIN, max.y),
      })
    },
    { signal },
  )
  const release = (end: PointerEvent) => {
    controller.abort()
    const velocity = speed.read(end.timeStamp)
    const nearest = (axis: 'x' | 'y') =>
      motion.get(axis) + project(velocity[axis]) > (MARGIN + max[axis]) / 2 ? max[axis] : MARGIN
    void motion.to({ scale: 1 }, 'press')
    void motion.to({ x: nearest('x'), y: nearest('y') }, 'gesture', velocity)
  }
  element.addEventListener('pointerup', release, { signal })
  element.addEventListener('pointercancel', release, { signal })
}
</script>

<template>
  <div ref="area" class="relative h-56 overflow-hidden rounded-card bg-surface-2">
    <div
      ref="card"
      class="slab absolute top-0 left-0 grid h-20 w-36 touch-none place-items-center rounded-card bg-surface-4 font-semibold text-strong"
      @pointerdown="grab"
    >
      Lánzame
    </div>
  </div>
</template>
