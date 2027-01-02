<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef } from 'vue'

import { motionOf } from '../motion'

/**
 * What is behind the current option of a menu: it slides to the next one. It goes inside the menu,
 * which has to be positioned, and looks for the option that says it is the current one.
 */
const CURRENT = '[aria-current="page"], [aria-selected="true"]'
const mark = useTemplateRef('mark')
let shown = false

function place(animate: boolean): void {
  const element = mark.value
  const menu = element?.parentElement
  if (!element || !menu) return
  const motion = motionOf(element)
  const option = menu.querySelector<HTMLElement>(CURRENT)
  if (!option) {
    if (shown) void motion.to({ opacity: 0 }, 'exit')
    shown = false
    return
  }
  // Offsets ignore transforms: it is the real place even while the option is pressed.
  const y = option.offsetTop
  element.style.left = `${option.offsetLeft}px`
  element.style.width = `${option.offsetWidth}px`
  element.style.height = `${option.offsetHeight}px`
  if (shown && animate) void motion.to({ y }, 'slide')
  else motion.set({ y })
  if (shown) return
  shown = true
  if (animate) void motion.to({ opacity: 1 }, 'ui')
  else motion.set({ opacity: 1 })
}

const changes = new MutationObserver(() => place(true))
const sizes = new ResizeObserver(() => place(false))
onMounted(() => {
  const menu = mark.value?.parentElement
  if (!mark.value || !menu) return
  motionOf(mark.value).set({ opacity: 0 })
  place(false)
  changes.observe(menu, { subtree: true, childList: true, attributeFilter: ['aria-current', 'aria-selected'] })
  sizes.observe(menu)
})
onBeforeUnmount(() => {
  changes.disconnect()
  sizes.disconnect()
})
</script>

<template>
  <span ref="mark" class="slide-mark" aria-hidden="true" />
</template>

<style scoped>
.slide-mark {
  position: absolute;
  top: 0;
  border-radius: var(--r-pill);
  background: var(--plain-hover);
  pointer-events: none;
}
</style>
