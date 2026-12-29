<script setup lang="ts">
import { ImageOff } from '@lucide/vue'
import { onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue'

import type { Screenshot } from '../ipc/bindings'
import { vPress } from '../motion'
import { smallPicture } from './files'

/** The small picture is only asked for when it is going to be seen. */
const { shot } = defineProps<{ shot: Screenshot; label: string }>()
const root = useTemplateRef('root')
const source = ref('')
const broken = ref(false)
let seen = false

const watcher = new IntersectionObserver(
  async ([entry]) => {
    seen = entry?.isIntersecting ?? false
    if (!seen || source.value) return
    try {
      source.value = await smallPicture(shot.instance, `screenshots/${shot.name}`, () => seen)
    } catch {
      broken.value = true
    }
  },
  { rootMargin: '300px' },
)
onMounted(() => root.value && watcher.observe(root.value))
onBeforeUnmount(() => {
  seen = false
  watcher.disconnect()
})
</script>

<template>
  <button ref="root" v-press type="button" class="shot" :aria-label="label">
    <img v-if="source" :src="source" alt="" draggable="false">
    <ImageOff v-else-if="broken" class="text-soft" />
    <span class="caption">{{ label }}</span>
  </button>
</template>

<style scoped>
.shot {
  position: relative;
  display: grid;
  overflow: hidden;
  aspect-ratio: 16 / 9;
  border-radius: var(--r-card);
  background: var(--surface-2);
  place-items: center;
}
.shot img {
  width: 100%;
  height: 100%;
  animation: appear 0.25s;
  object-fit: cover;
}
@keyframes appear {
  from {
    opacity: 0;
  }
}
.caption {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  overflow: hidden;
  padding: 26px 12px 9px;
  background: linear-gradient(transparent, rgb(0 0 0 / 80%));
  color: #fff;
  font-size: 12px;
  font-weight: 600;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
