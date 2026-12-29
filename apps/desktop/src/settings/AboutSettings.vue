<script setup lang="ts">
import { Code } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { commands } from '../ipc/bindings'
import { useApp } from '../stores/app'
import UiButton from '../ui/UiButton.vue'

const { t } = useI18n()
const app = useApp()
const open = () => commands.openPlace({ type: 'repository' }).catch(report)
</script>

<template>
  <div class="grid justify-items-start gap-4">
    <div v-if="app.info">
      <h2 class="text-2xl">{{ app.info.name }}</h2>
      <p class="tabular-nums select-text">{{ t('app.version', { version: app.info.version }) }}</p>
    </div>
    <p>{{ t('about.license') }}</p>
    <!-- Required by the brand guidelines of Minecraft. It is never translated. -->
    <p lang="en" class="text-strong">
      NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.
    </p>
    <p>{{ t('about.credits') }}</p>
    <UiButton @click="open"><Code /> {{ t('about.source') }}</UiButton>
  </div>
</template>
