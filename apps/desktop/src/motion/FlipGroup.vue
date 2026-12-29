<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef } from 'vue'

import { motionOf } from './motion'

/** Children slide to their new place when another one appears, leaves or changes its size. */
const { anchor = 'start' } = defineProps<{ anchor?: 'start' | 'end' }>()

const root = useTemplateRef('root')
const places = new Map<HTMLElement, { x: number; y: number }>()

function children(): HTMLElement[] {
  return [...(root.value?.children ?? [])].filter((child) => child instanceof HTMLElement)
}

function measure(child: HTMLElement) {
  const bottom = anchor === 'end' ? (root.value?.offsetHeight ?? 0) : 0
  // Offsets ignore transforms: they are the real place even during an animation.
  return { x: child.offsetLeft, y: child.offsetTop - bottom }
}

function update(): void {
  const present = children()
  for (const child of present) {
    const before = places.get(child)
    const now = measure(child)
    places.set(child, now)
    if (!before) {
      sizes.observe(child)
      continue
    }
    const [dx, dy] = [before.x - now.x, before.y - now.y]
    if (dx === 0 && dy === 0) continue
    const motion = motionOf(child)
    const speed = { x: motion.velocity('x'), y: motion.velocity('y') }
    motion.set({ x: motion.get('x') + dx, y: motion.get('y') + dy })
    void motion.to({ x: 0, y: 0 }, 'ui', speed)
  }
  for (const child of places.keys()) {
    if (present.includes(child)) continue
    places.delete(child)
    sizes.unobserve(child)
  }
}

// Both run before the next paint, so the jump is never seen.
const sizes = new ResizeObserver(update)
const list = new MutationObserver(update)

onMounted(() => {
  if (!root.value) return
  update()
  list.observe(root.value, { childList: true })
})
onBeforeUnmount(() => {
  sizes.disconnect()
  list.disconnect()
})
</script>

<template>
  <div ref="root" class="relative"><slot /></div>
</template>
