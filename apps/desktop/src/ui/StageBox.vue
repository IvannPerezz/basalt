<script setup lang="ts">
import { nextTick, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/** Steps of a dialog. The height goes from one to the next, and the new one comes in. */
const { stage } = defineProps<{ stage: string }>()
const box = useTemplateRef('box')
const inner = useTemplateRef('inner')

watch(
  () => stage,
  async () => {
    const from = box.value?.offsetHeight ?? 0
    await nextTick()
    if (!box.value || !inner.value) return
    const element = box.value
    const height = motionOf(element)
    const content = motionOf(inner.value)
    height.set({ height: from })
    content.set({ y: 10, opacity: 0 })
    element.style.overflow = 'clip'
    void content.to({ y: 0, opacity: 1 }, 'ui')
    if (await height.to({ height: inner.value.offsetHeight }, 'ui')) element.style.overflow = ''
  },
)
</script>

<template>
  <div ref="box"><div ref="inner"><slot /></div></div>
</template>
