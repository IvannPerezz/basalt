<script setup lang="ts">
import { defineAsyncComponent, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { commands, type AppInfo } from './ipc/bindings'
import TitleBar from './ui/TitleBar.vue'

// Not part of the released app.
const Gallery = import.meta.env.DEV
  ? defineAsyncComponent(() => import('./gallery/GalleryView.vue'))
  : undefined

const { t } = useI18n()
const info = ref<AppInfo>()
const failed = ref(false)

onMounted(async () => {
  if (Gallery) return
  try {
    info.value = await commands.appInfo()
  } catch (error) {
    console.error(error)
    failed.value = true
  }
})
</script>

<template>
  <component :is="Gallery" v-if="Gallery" />
  <template v-else>
    <TitleBar />
    <main class="grid h-screen place-content-center justify-items-center">
      <template v-if="info">
        <h1 class="text-3xl">{{ info.name }}</h1>
        <p class="mt-2 tabular-nums">{{ t('app.version', { version: info.version }) }}</p>
      </template>
      <p v-else-if="failed" role="alert">{{ t('error.internal') }}</p>
    </main>
  </template>
</template>
