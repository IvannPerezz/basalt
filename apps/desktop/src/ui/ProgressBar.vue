<script setup lang="ts">
import { onMounted, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/** From 0 to 1. It neither bounces nor goes back. */
const { value } = defineProps<{ value: number; label: string }>()
const bar = useTemplateRef('bar')

onMounted(() => bar.value && motionOf(bar.value).set({ scaleX: value }))
watch(
  () => value,
  (now, before) => {
    if (!bar.value) return
    // Going back means that another task starts.
    if (now < before) motionOf(bar.value).set({ scaleX: now })
    else void motionOf(bar.value).to({ scaleX: now }, 'ui')
  },
)
</script>

<template>
  <div
    class="h-1.5 overflow-hidden rounded-(--r-pill) bg-(--plain-hover)"
    role="progressbar"
    :aria-label="label"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="Math.round(value * 100)"
  >
    <div ref="bar" class="h-full origin-left bg-accent" />
  </div>
</template>
