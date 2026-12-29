<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import ScreenshotsPanel from '../instance/ScreenshotsPanel.vue'
import LoadGate from '../shell/LoadGate.vue'

const { t } = useI18n()
</script>

<template>
  <div class="mx-auto max-w-6xl p-6">
    <h1 class="sr-only">{{ t('nav.screenshots') }}</h1>
    <LoadGate><ScreenshotsPanel /></LoadGate>
  </div>
</template>
