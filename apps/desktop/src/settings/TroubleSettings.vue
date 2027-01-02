<script setup lang="ts">
import { FileArchive, FolderOpen } from '@lucide/vue'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { commands } from '../ipc/bindings'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const working = ref('')
async function run(what: string, action: () => Promise<unknown>, done: string): Promise<void> {
  working.value = what
  try {
    // Nothing was done if the user changed their mind.
    if ((await action()) !== false) notify('success', done)
  } catch (error) {
    report(error)
  } finally {
    working.value = ''
  }
}
const folder = () => commands.openPlace({ type: 'backups' }).catch(report)
</script>

<template>
  <div class="grid gap-7">
    <SettingRow :label="t('trouble.cache')" :help="t('trouble.cache_help')">
      <UiButton
        :loading="working === 'cache'"
        @click="run('cache', () => commands.clearCache(), t('trouble.cache_done'))"
      >
        {{ t('trouble.clear') }}
      </UiButton>
    </SettingRow>
    <SettingRow :label="t('trouble.backups')" :help="t('trouble.backups_help')">
      <UiButton @click="folder"><FolderOpen /> {{ t('files.open_folder') }}</UiButton>
    </SettingRow>
    <SettingRow :label="t('trouble.diagnosis')" :help="t('trouble.diagnosis_help')">
      <UiButton
        :loading="working === 'diagnosis'"
        @click="run('diagnosis', () => commands.saveDiagnosis(), t('trouble.diagnosis_done'))"
      >
        <FileArchive /> {{ t('trouble.export') }}
      </UiButton>
    </SettingRow>
  </div>
</template>
