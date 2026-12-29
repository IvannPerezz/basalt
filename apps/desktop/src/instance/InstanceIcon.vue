<script setup lang="ts">
import { computed } from 'vue'

/** Picture of an instance, or its first letter over a color that depends on its name. */
const { instance, size = 48 } = defineProps<{
  instance: { name: string; icon?: string | null }
  size?: number
}>()

const letter = computed(() => [...instance.name.trim()][0]?.toUpperCase() ?? '?')
const hue = computed(() => [...instance.name].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) % 360, 7))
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
      background: instance.icon ? undefined : `hsl(${hue} 42% 32%)`,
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
:global([data-design='basalt'] .icon[data-icon]) {
  border-radius: 12%;
}
</style>
