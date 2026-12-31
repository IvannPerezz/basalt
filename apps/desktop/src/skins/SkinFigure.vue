<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'

import type { SkinVariant } from '../ipc/bindings'
import { multiply, turnX, turnZ, type PartName } from './model'
import SkinFront from './SkinFront.vue'
import { shoot } from './snapshot'

/** A player in 3D that does not move. There can be many. */
const { texture, variant, turned = false } = defineProps<{
  texture: string
  variant: SkinVariant
  /** Looks to the other side. */
  turned?: boolean
}>()
const canvas = useTemplateRef('canvas')
const pose = (part: PartName) =>
  part === 'rightArm' ? multiply(turnZ(-0.08), turnX(0.05)) : part === 'leftArm' ? multiply(turnZ(0.08), turnX(-0.05)) : turnX(0)
const flat = ref(false)
let attempt = 0

async function draw(): Promise<void> {
  const element = canvas.value
  if (!element?.width) return
  const mine = ++attempt
  const wanted = () => mine === attempt
  try {
    const shot = { texture, variant, cape: null, yaw: turned ? 0.45 : -0.45, pose }
    if (!(await shoot(element, shot, wanted)) && wanted()) flat.value = true
  } catch (error) {
    // The picture cannot be read. Its name is still there.
    console.warn(error)
  }
}
const sizes = new ResizeObserver(() => {
  const element = canvas.value
  if (!element) return
  const scale = Math.min(devicePixelRatio, 2)
  const [width, height] = [Math.round(element.clientWidth * scale), Math.round(element.clientHeight * scale)]
  if (element.width === width && element.height === height) return
  element.width = width
  element.height = height
  void draw()
})
onMounted(() => canvas.value && sizes.observe(canvas.value))
onBeforeUnmount(() => {
  attempt++
  sizes.disconnect()
})
watch(() => [texture, variant, turned], draw)
</script>

<template>
  <SkinFront v-if="flat" :texture :variant class="mx-auto" />
  <canvas v-else ref="canvas" width="0" height="0" aria-hidden="true" />
</template>
