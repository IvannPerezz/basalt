<script setup lang="ts">
import { Box } from '@lucide/vue'
import { ref, watch } from 'vue'

const { url, size = 48 } = defineProps<{ url?: string | null | undefined; size?: number }>()
const failed = ref(false)
watch(
  () => url,
  () => (failed.value = false),
)
</script>

<template>
  <span class="icon" data-icon aria-hidden="true" :style="{ width: `${size}px`, height: `${size}px` }">
    <img v-if="url && !failed" :src="url" alt="" loading="lazy" draggable="false" @error="failed = true">
    <Box v-else :size="size * 0.5" />
  </span>
</template>

<style scoped>
.icon {
  display: grid;
  flex: none;
  place-items: center;
  overflow: hidden;
  border-radius: 24%;
  background: var(--plain);
  color: var(--text-soft);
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
