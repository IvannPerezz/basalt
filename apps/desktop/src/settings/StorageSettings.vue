<script setup lang="ts">
import { CircleAlert, FolderOpen, Trash2 } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type StorageUse } from '../ipc/bindings'
import { useApp } from '../stores/app'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const { bytes } = useFormat()
const app = useApp()
const use = ref<StorageUse>()
const failure = ref('')
const working = ref('')

async function measure(): Promise<void> {
  failure.value = ''
  try {
    use.value = await commands.storage()
  } catch (error) {
    failure.value = errorText(error)
  }
}
onMounted(measure)

async function free(what: string, action: () => Promise<unknown>): Promise<void> {
  working.value = what
  try {
    await action()
    await measure()
  } catch (error) {
    report(error)
  } finally {
    working.value = ''
  }
}
const folder = () => commands.openPlace({ type: 'data' }).catch(report)
/** The last part is a hash or the name of the release. */
const javaName = (id: string) => id.split('/').slice(1).join(' ')
</script>

<template>
  <div class="grid gap-6">
    <SettingRow v-if="app.settings" :label="t('storage.concurrency')" :help="t('storage.concurrency_help')">
      <label class="field w-24">
        <input
          type="number"
          min="1"
          max="64"
          :value="app.settings.concurrency"
          :aria-label="t('storage.concurrency')"
          @change="app.change({ concurrency: Math.round(Number(($event.target as HTMLInputElement).value)) || 0 })"
        >
      </label>
    </SettingRow>
    <StateMessage v-if="failure" alert :icon="CircleAlert" :title="t('state.failed')" :text="failure">
      <UiButton @click="measure">{{ t('state.retry') }}</UiButton>
    </StateMessage>
    <div v-else-if="!use" class="grid gap-3" role="status" :aria-label="t('state.loading')">
      <SkeletonBox v-for="i in 4" :key="i" class="h-12" />
    </div>
    <template v-else>
      <SettingRow :label="t('storage.instances')" :help="t('storage.instances_help')">
        <span class="font-semibold text-strong tabular-nums">{{ bytes(use.instances) }}</span>
      </SettingRow>
      <SettingRow :label="t('storage.game')" :help="t('storage.game_help')">
        <span class="font-semibold text-strong tabular-nums">{{ bytes(use.game_files) }}</span>
      </SettingRow>
      <SettingRow :label="t('storage.cache')" :help="t('storage.cache_help')">
        <span class="font-semibold text-strong tabular-nums">{{ bytes(use.cache) }}</span>
        <UiButton :loading="working === 'cache'" @click="free('cache', () => commands.clearCache())">
          {{ t('storage.clear') }}
        </UiButton>
      </SettingRow>
      <section v-if="use.java.length" class="grid gap-2">
        <h2 class="text-base font-semibold">{{ t('storage.java') }}</h2>
        <p class="text-soft">{{ t('storage.java_help') }}</p>
        <ul class="grid gap-1">
          <li v-for="{ id, size } in use.java" :key="id" class="flex items-center gap-3">
            <span class="min-w-0 flex-1 truncate">{{ javaName(id) }}</span>
            <span class="font-semibold text-strong tabular-nums">{{ bytes(size) }}</span>
            <UiButton
              icon
              variant="quiet"
              :loading="working === id"
              :aria-label="t('storage.remove_java', { name: javaName(id) })"
              @click="free(id, () => commands.removeJava(id))"
            >
              <Trash2 />
            </UiButton>
          </li>
        </ul>
      </section>
    </template>
    <UiButton class="justify-self-start" @click="folder"><FolderOpen /> {{ t('storage.open') }}</UiButton>
  </div>
</template>
