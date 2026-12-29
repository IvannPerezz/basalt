<script setup lang="ts">
import { onMounted, useTemplateRef, watch } from 'vue'

import { load } from './model'

/** Outside of a cape. */
const { texture } = defineProps<{ texture: string }>()
const canvas = useTemplateRef('canvas')
async function draw(): Promise<void> {
  const image = await load(texture).catch(() => undefined)
  const context = canvas.value?.getContext('2d')
  context?.clearRect(0, 0, 10, 16)
  if (image) context?.drawImage(image, 1, 1, 10, 16, 0, 0, 10, 16)
}
onMounted(draw)
watch(() => texture, draw)
</script>

<template>
  <canvas ref="canvas" width="10" height="16" aria-hidden="true" />
</template>

<style scoped>
canvas {
  aspect-ratio: 10 / 16;
  border-radius: 3px;
  image-rendering: pixelated;
}
</style>
