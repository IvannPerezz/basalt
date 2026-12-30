<script setup lang="ts">
import { nextTick, useTemplateRef, watch } from 'vue'
import { useRoute } from 'vue-router'

import { motionOf } from '../motion'

/** The current screen. A new one rises a little instead of appearing at once. */
const route = useRoute()
const page = useTemplateRef('page')

watch(
  () => (route.name === 'settings' || route.name === 'discover' ? route.name : route.path),
  async () => {
    await nextTick()
    if (!page.value) return
    page.value.scrollTop = 0
    // Moving what is inside would show the scrollbar for a moment.
    const motion = motionOf(page.value)
    motion.set({ y: 10, opacity: 0 })
    void motion.to({ y: 0, opacity: 1 }, 'ui')
  },
)

// Each section of the settings starts at its top.
watch(
  () => route.params.section,
  () => page.value?.scrollTo(0, 0),
  { flush: 'post' },
)
</script>

<template>
  <main ref="page" class="min-w-0 overflow-x-hidden overflow-y-auto pt-11">
    <div class="h-full">
      <RouterView v-slot="{ Component }">
        <component :is="Component" :key="['instance', 'project', 'server'].includes(String($route.name)) ? $route.path : $route.name" />
      </RouterView>
    </div>
  </main>
</template>
