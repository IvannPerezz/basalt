<script setup lang="ts">
import { onMounted, useTemplateRef, watch } from 'vue'

import type { SkinVariant } from '../ipc/bindings'
import { front, load } from './model'

/** The player from the front, flat. There can be many: each 3D view needs its own part of the GPU. */
const { texture, variant } = defineProps<{ texture: string; variant: SkinVariant }>()
const canvas = useTemplateRef('canvas')

async function draw(): Promise<void> {
  const wanted = texture
  const image = await load(wanted).catch(() => undefined)
  const context = canvas.value?.getContext('2d')
  if (!context || wanted !== texture) return
  context.clearRect(0, 0, 16, 32)
  if (!image) return
  for (const { from, x, y } of front(variant)) {
    context.drawImage(image, from.x, from.y, from.width, from.height, x, y, from.width, from.height)
  }
}
onMounted(draw)
watch(() => [texture, variant], draw)
</script>

<template>
  <canvas ref="canvas" width="16" height="32" aria-hidden="true" />
</template>

<style scoped>
canvas {
  aspect-ratio: 1 / 2;
  image-rendering: pixelated;
}
</style>
