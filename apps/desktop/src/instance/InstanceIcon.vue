<script setup lang="ts">
import { computed } from 'vue'

import { colorOf, letterOf } from './recipe'

/** Picture of an instance, or its first letter over a color that depends on its name. */
const { instance, size = 48 } = defineProps<{
  instance: { name: string; icon?: string | null }
  size?: number
}>()

const letter = computed(() => letterOf(instance.name))
const color = computed(() => colorOf(instance.name))
</script>

<template>
  <span
    class="icon"
    aria-hidden="true"
    data-icon
    :style="{
      width: `${size}px`,
      height: `${size}px`,
      fontSize: `${size * 0.48}px`,
      background: instance.icon ? undefined : color,
    }"
  >
    <img v-if="instance.icon" :src="instance.icon" alt="" draggable="false">
    <template v-else>{{ letter }}</template>
  </span>
</template>

<style scoped>
.icon {
  display: grid;
  flex: none;
  place-items: center;
  overflow: hidden;
  border-radius: 24%;
  color: #fff;
  font-weight: 800;
  line-height: 1;
}
img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
</style>
