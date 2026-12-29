<script setup lang="ts">
import { nextTick, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/** The content enters from the side of the chosen tab. `index` is the position of that tab. */
const { index } = defineProps<{ index: number }>()
const panel = useTemplateRef('panel')

watch(
  () => index,
  async (now, before) => {
    await nextTick()
    if (!panel.value) return
    const motion = motionOf(panel.value)
    motion.set({ x: Math.sign(now - before) * 28, opacity: 0 })
    void motion.to({ x: 0 }, 'bouncy')
    void motion.to({ opacity: 1 }, 'ui')
  },
)
</script>

<template>
  <div ref="panel" role="tabpanel"><slot /></div>
</template>
