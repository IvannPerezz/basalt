<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import { useApp } from '../stores/app'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const app = useApp()
const shared = ['options', 'servers', 'resource_packs', 'commands', 'hotbars'] as const
</script>

<template>
  <div v-if="app.settings" class="grid gap-7">
    <SettingRow v-for="what in shared" :key="what" :label="t(`sync.${what}`)" :help="t(`sync.${what}_help`)">
      <ToggleSwitch
        :model-value="app.settings.share[what] ?? false"
        :label="t(`sync.${what}`)"
        @update:model-value="app.change({ share: { ...app.settings.share, [what]: $event } })"
      />
    </SettingRow>
  </div>
</template>
