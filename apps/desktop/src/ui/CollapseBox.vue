<script setup lang="ts">
import { nextTick, ref, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/** Content that opens and closes by its height, pushing what is below. */
const { open } = defineProps<{ open: boolean }>()
const mounted = ref(open)
const box = useTemplateRef('box')
const inner = useTemplateRef('inner')

watch(
  () => open,
  async (isOpen) => {
    const from = box.value?.offsetHeight ?? 0
    mounted.value = true
    await nextTick()
    const element = box.value
    if (!element || !inner.value) return
    const motion = motionOf(element)
    const opacity = from ? motion.get('opacity') : 0
    motion.set({ height: from, opacity })
    element.style.overflow = 'hidden'
    const target = isOpen ? { height: inner.value.offsetHeight, opacity: 1 } : { height: 0, opacity: 0 }
    if (!(await motion.to(target, 'ui'))) return
    element.style.overflow = ''
    mounted.value = isOpen
  },
)
</script>

<template>
  <div v-if="mounted" ref="box" :inert="!open">
    <div ref="inner"><slot /></div>
  </div>
</template>
