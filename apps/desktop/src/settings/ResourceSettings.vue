<script setup lang="ts">
import { CircleAlert, FolderOpen, Trash2 } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type DataFolder, type DataMove, type StorageUse } from '../ipc/bindings'
import { useApp } from '../stores/app'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import MoveDialog from './MoveDialog.vue'
import SettingRow from './SettingRow.vue'
import SpaceBar from './SpaceBar.vue'

const { t } = useI18n()
const { bytes } = useFormat()
const app = useApp()
const use = ref<StorageUse>()
const folder = ref<DataFolder>()
const failure = ref('')
const working = ref('')
const plan = ref<DataMove>()
const moving = ref(false)

const parts = computed(() => {
  if (!use.value) return []
  const { instances, game_files, java, cache, unused } = use.value
  return [
    { name: 'instances', size: instances },
    { name: 'game', size: game_files },
    { name: 'java', size: java.reduce((sum, { size }) => sum + size, 0) },
    { name: 'cache', size: cache },
    { name: 'unused', size: unused },
  ] as const
})

async function measure(): Promise<void> {
  failure.value = ''
  try {
    ;[use.value, folder.value] = await Promise.all([commands.storage(), commands.dataFolder()])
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
async function choose(): Promise<void> {
  working.value = 'move'
  try {
    const chosen = await commands.planMove()
    if (!chosen) return
    plan.value = chosen
    moving.value = true
  } catch (error) {
    report(error)
  } finally {
    working.value = ''
  }
}
const see = () => commands.openPlace({ type: 'data' }).catch(report)
/** The last part is a hash or the name of the release. */
const javaName = (id: string) => id.split('/').slice(1).join(' ')
</script>

<template>
  <div class="grid gap-7">
    <StateMessage v-if="failure" alert :icon="CircleAlert" :title="t('state.failed')" :text="failure">
      <UiButton @click="measure">{{ t('state.retry') }}</UiButton>
    </StateMessage>
    <div v-else-if="!use || !folder" class="grid gap-3" role="status" :aria-label="t('state.loading')">
      <SkeletonBox v-for="i in 4" :key="i" class="h-12" />
    </div>
    <template v-else>
      <SpaceBar :parts="[...parts]" />
      <SettingRow :label="t('storage.unused')" :help="t('storage.unused_help')">
        <UiButton
          :disabled="!use.unused"
          :loading="working === 'unused'"
          @click="free('unused', () => commands.clearUnused())"
        >
          {{ t('storage.clear_unused') }}
        </UiButton>
      </SettingRow>
      <SettingRow :label="t('storage.folder')" :help="folder.path">
        <div class="flex gap-2">
          <UiButton icon :aria-label="t('files.open_folder')" @click="see"><FolderOpen /></UiButton>
          <UiButton :loading="working === 'move'" @click="choose">{{ t('storage.change') }}</UiButton>
        </div>
      </SettingRow>
      <SettingRow
        v-if="folder.left"
        :label="t('storage.left', { size: bytes(folder.left.size) })"
        :help="folder.left.path"
      >
        <UiButton variant="danger" :loading="working === 'left'" @click="free('left', () => commands.removeLeftData())">
          {{ t('storage.remove_left') }}
        </UiButton>
      </SettingRow>
    </template>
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
    <section v-if="use?.java.length" class="grid gap-2">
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
    <MoveDialog v-model:open="moving" :plan />
  </div>
</template>
