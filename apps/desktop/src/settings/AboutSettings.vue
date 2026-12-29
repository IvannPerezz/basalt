<script setup lang="ts">
import { Code, Download, RefreshCw } from '@lucide/vue'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands } from '../ipc/bindings'
import { useApp } from '../stores/app'
import UiButton from '../ui/UiButton.vue'

const { t } = useI18n()
const app = useApp()
const working = ref(false)
const answer = ref('')
const failure = ref('')
async function attempt(action: () => Promise<void>): Promise<void> {
  working.value = true
  answer.value = failure.value = ''
  try {
    await action()
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    working.value = false
  }
}
const look = () =>
  attempt(async () => {
    await app.lookForUpdate()
    if (!app.update) answer.value = t('update.none')
  })
const install = () => attempt(() => commands.installUpdate().then(() => undefined))
const open = () => commands.openPlace({ type: 'repository' }).catch(report)
</script>

<template>
  <div class="grid justify-items-start gap-4">
    <div v-if="app.info">
      <h2 class="text-2xl">{{ app.info.name }}</h2>
      <p class="tabular-nums select-text">{{ t('app.version', { version: app.info.version }) }}</p>
    </div>
    <div v-if="app.info?.updates" class="grid justify-items-start gap-2">
      <template v-if="app.update">
        <p class="font-semibold text-strong">{{ t('update.new', { version: app.update.version }) }}</p>
        <p class="text-soft">{{ t('update.help') }}</p>
        <UiButton variant="primary" :loading="working" @click="install"><Download /> {{ t('update.install') }}</UiButton>
      </template>
      <UiButton v-else :loading="working" @click="look"><RefreshCw /> {{ t('update.look') }}</UiButton>
      <p role="status" class="text-soft">{{ answer }}</p>
      <p v-if="failure" role="alert" class="text-(--danger-text)">{{ failure }}</p>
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
