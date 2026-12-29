<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { commands, type AppInfo } from './ipc/bindings'

const { t } = useI18n()
const info = ref<AppInfo>()
const failed = ref(false)

onMounted(async () => {
  try {
    info.value = await commands.appInfo()
  } catch (error) {
    console.error(error)
    failed.value = true
  }
})
</script>

<template>
  <main>
    <template v-if="info">
      <h1>{{ info.name }}</h1>
      <p>{{ t('app.version', { version: info.version }) }}</p>
    </template>
    <p v-else-if="failed" role="alert">{{ t('error.internal') }}</p>
  </main>
</template>
