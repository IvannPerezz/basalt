<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import ScreenshotsPanel from '../instance/ScreenshotsPanel.vue'
import LoadGate from '../shell/LoadGate.vue'

const { t } = useI18n()
</script>

<template>
  <div class="mx-auto flex min-h-full max-w-6xl flex-col p-6">
    <h1 class="sr-only">{{ t('nav.screenshots') }}</h1>
    <LoadGate><ScreenshotsPanel class="flex flex-1 flex-col" /></LoadGate>
  </div>
</template>
