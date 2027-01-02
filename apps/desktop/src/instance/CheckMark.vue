<script setup lang="ts">
import { Check } from '@lucide/vue'
import { onMounted, useTemplateRef, watch } from 'vue'

import { motionOf } from '../motion'

/** Mark of something that can be chosen together with others. */
const { on } = defineProps<{ on: boolean }>()
const mark = useTemplateRef('mark')
onMounted(() => mark.value && motionOf(mark.value).set({ scale: on ? 1 : 0, opacity: on ? 1 : 0 }))
watch(
  () => on,
  () => {
    if (!mark.value) return
    void motionOf(mark.value).to({ scale: on ? 1 : 0 }, on ? 'bouncy' : 'exit')
    void motionOf(mark.value).to({ opacity: on ? 1 : 0 }, 'exit')
  },
)
</script>

<template>
  <span class="box" aria-hidden="true"><span ref="mark" class="mark"><Check :size="14" :stroke-width="3" /></span></span>
</template>

<style scoped>
.box,
.mark {
  display: grid;
  width: 22px;
  height: 22px;
  flex: none;
  place-items: center;
  border-radius: 50%;
}
.box {
  box-shadow: inset 0 0 0 1.5px var(--plain-line);
}
.mark {
  background: var(--accent);
  color: var(--on-accent);
}
</style>
