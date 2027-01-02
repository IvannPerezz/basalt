<script setup lang="ts">
import { FolderOpen } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { commands } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const folder = () => commands.openPlace({ type: 'data' }).catch(report)
</script>

<template>
  <div class="grid gap-7">
    <SettingRow :label="t('trouble.data')" :help="t('trouble.data_help')">
      <UiButton @click="folder"><FolderOpen /> {{ t('files.open_folder') }}</UiButton>
    </SettingRow>
  </div>
</template>
