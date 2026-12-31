<script setup lang="ts">
import { Star } from '@lucide/vue'
import { ref, watch } from 'vue'

import { vPress } from '../motion'
import SkinFigure from './SkinFigure.vue'
import { clothes } from './snapshot'
import type { Outfit } from './wardrobe'

/** The head and the chest of a skin, with the color of its clothes behind. */
const { outfit } = defineProps<{
  outfit: Outfit
  name: string
  picked: boolean
  favorite?: boolean
  turned?: boolean
}>()

const light = ref<string>()
watch(
  () => outfit.texture,
  async (texture) => {
    // Without it, the light has no color.
    const color = await clothes(texture).catch(() => undefined)
    if (texture === outfit.texture) light.value = color
  },
  { immediate: true },
)
</script>

<template>
  <button v-press type="button" class="tile" :class="{ picked }" :aria-pressed="picked" :aria-label="name" :style="{ '--light': light }">
    <SkinFigure class="figure" :texture="outfit.texture" :variant="outfit.variant" :turned />
    <span class="name"><span class="min-w-0 flex-1 truncate">{{ name }}</span> <Star v-if="favorite" :size="14" fill="currentColor" class="flex-none text-(--warn-text)" /></span>
  </button>
</template>

<style scoped>
.tile {
  position: relative;
  width: 132px;
  height: var(--tile);
  flex: none;
  overflow: hidden;
  border-radius: var(--r-panel);
  background: linear-gradient(160deg, color-mix(in srgb, var(--light, var(--surface-5)) 45%, var(--surface-2)), var(--surface-2) 78%);
}
/* Over the picture, which covers any shadow of the button. */
.tile::after {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  content: '';
  pointer-events: none;
}
.tile:hover::after {
  box-shadow: inset 0 0 0 1px var(--plain-line);
}
.tile.picked::after {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.figure {
  position: absolute;
  top: 0;
  left: 50%;
  width: 176px;
  height: 264px;
  margin-left: -88px;
}
.name {
  position: absolute;
  inset: auto 0 0;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 28px 10px 9px;
  background: linear-gradient(transparent, var(--surface-2) 62%);
  color: var(--text-strong);
  font-size: 13px;
  font-weight: 600;
  text-align: left;
}
</style>
