<script setup lang="ts">
import { nextTick, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/**
 * The content enters from the side of the chosen tab, or from below or above if they are in a column.
 * `index` is the position of that tab.
 */
const { index, vertical = false } = defineProps<{ index: number; vertical?: boolean }>()
const panel = useTemplateRef('panel')

watch(
  () => index,
  async (now, before) => {
    await nextTick()
    if (!panel.value) return
    const motion = motionOf(panel.value)
    const side = Math.sign(now - before)
    motion.set(vertical ? { y: side * 48, opacity: 0 } : { x: side * 28, opacity: 0 })
    void motion.to(vertical ? { y: 0 } : { x: 0 }, 'bouncy')
    void motion.to({ opacity: 1 }, 'ui')
  },
)
</script>

<template>
  <div ref="panel" role="tabpanel"><slot /></div>
</template>
