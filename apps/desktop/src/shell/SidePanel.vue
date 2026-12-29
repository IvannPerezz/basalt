<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'

/** Content of a screen for the right panel. Without room for it, `narrow` appears in its place. */
defineSlots<{ default: () => unknown; narrow?: () => unknown }>()
// The same width that shows the panel in `App.vue`.
const query = matchMedia('(min-width: 64rem)')
const wide = ref(query.matches)
const update = () => (wide.value = query.matches)
query.addEventListener('change', update)
onBeforeUnmount(() => query.removeEventListener('change', update))
</script>

<template>
  <Teleport v-if="wide" defer to="#side-panel"><slot /></Teleport>
  <slot v-else name="narrow" />
</template>
