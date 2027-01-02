<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, useRoute, useRouter, type RouteLocationRaw } from 'vue-router'

import { vPress } from '../motion'

/** Icon of the side bar, with its name next to it when the pointer is over. */
const { to, label } = defineProps<{ to?: RouteLocationRaw; label: string }>()
const route = useRoute()
const router = useRouter()

const here = computed(() => {
  if (!to) return false
  const target = router.resolve(to)
  if (target.name === 'settings' || target.name === 'discover') return route.name === target.name
  return target.path === route.path
})
</script>

<template>
  <component
    :is="to ? RouterLink : 'button'"
    v-press
    v-bind="to ? { to } : { type: 'button' }"
    class="link"
    :class="{ here }"
    :aria-label="label"
    :aria-current="here ? 'page' : undefined"
    draggable="false"
  >
    <slot />
    <span class="tip" aria-hidden="true">{{ label }}</span>
  </component>
</template>

<style scoped>
.link {
  position: relative;
  display: grid;
  width: 44px;
  height: 44px;
  flex: none;
  place-items: center;
  border-radius: 14px;
  color: var(--text-soft);
  cursor: default;
  transition: color 0.15s;
}
.link :deep(svg) {
  width: 22px;
  height: 22px;
}
.link :deep([data-icon]) {
  transition: filter 0.15s;
}
/* Only the current one has something behind, which is the `SlideMark` of the bar. */
.link:hover {
  color: var(--text-strong);
}
.link:hover :deep([data-icon]) {
  filter: brightness(1.2);
}
.link.here {
  color: var(--accent-text);
}
.tip {
  position: absolute;
  left: calc(100% + 8px);
  max-width: 240px;
  overflow: hidden;
  border-radius: 8px;
  padding: 5px 10px;
  background: var(--surface-5);
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35);
  color: var(--text-strong);
  font-weight: 600;
  opacity: 0;
  pointer-events: none;
  text-overflow: ellipsis;
  transform: translateX(-4px);
  transition:
    opacity 0.12s,
    transform 0.12s;
  visibility: hidden;
  white-space: nowrap;
}
.link:hover .tip,
.link:focus-visible .tip {
  opacity: 1;
  transform: none;
  visibility: visible;
}
</style>
