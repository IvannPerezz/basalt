<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useApp } from '../stores/app'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiTabs from '../ui/UiTabs.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const app = useApp()
const windows = computed(() =>
  (['keep', 'minimize', 'close'] as const).map((value) => ({ value, label: t(`behavior.on_play.${value}`) })),
)
const channels = computed(() =>
  (['release', 'beta', 'alpha'] as const).map((value) => ({ value, label: t(`channel.${value}`) })),
)
const switches = computed(() => [
  'playtime' as const,
  'quick_install' as const,
  'notices' as const,
  ...(app.info?.discord ? ['discord' as const] : []),
])
</script>

<template>
  <div v-if="app.settings" class="grid gap-7">
    <SettingRow :label="t('behavior.on_play.label')" :help="t('behavior.on_play.help')">
      <UiTabs
        :model-value="app.settings.on_play"
        :options="windows"
        :label="t('behavior.on_play.label')"
        role="radiogroup"
        @update:model-value="app.change({ on_play: $event })"
      />
    </SettingRow>
    <SettingRow v-for="name in switches" :key="name" :label="t(`behavior.${name}`)" :help="t(`behavior.${name}_help`)">
      <ToggleSwitch
        :model-value="app.settings[name]"
        :label="t(`behavior.${name}`)"
        @update:model-value="app.change({ [name]: $event })"
      />
    </SettingRow>
    <SettingRow :label="t('behavior.channel.label')" :help="t('behavior.channel.help')">
      <UiTabs
        :model-value="app.settings.channel"
        :options="channels"
        :label="t('behavior.channel.label')"
        role="radiogroup"
        @update:model-value="app.change({ channel: $event })"
      />
    </SettingRow>
  </div>
</template>
