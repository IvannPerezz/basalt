<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { appearance } from '../appearance'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiTabs from '../ui/UiTabs.vue'
import { isMac } from '../window'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
/** There is nothing to choose while there is only one. */
const designs = computed(() => (['obsidian'] as const).map((value) => ({ value, label: t(`appearance.design.${value}`) })))
const themes = computed(() =>
  (['oled', 'dark', 'light', 'system'] as const).map((value) => ({
    value,
    label: t(`appearance.theme.${value}`),
  })),
)
const levels = computed(() =>
  (['full', 'reduced', 'none'] as const).map((value) => ({ value, label: t(`appearance.motion.${value}`) })),
)
const buttons = [
  { value: 'mac', label: 'macOS' },
  { value: 'windows', label: 'Windows' },
] as const
</script>

<template>
  <div class="grid gap-7">
    <SettingRow v-if="designs.length > 1" :label="t('appearance.design.label')" :help="t('appearance.design.help')">
      <UiTabs v-model="appearance.design" :options="designs" :label="t('appearance.design.label')" role="radiogroup" />
    </SettingRow>
    <SettingRow :label="t('appearance.theme.label')">
      <UiTabs v-model="appearance.theme" :options="themes" :label="t('appearance.theme.label')" role="radiogroup" />
    </SettingRow>
    <SettingRow v-if="!isMac" :label="t('appearance.buttons')">
      <UiTabs v-model="appearance.windowButtons" :options="buttons" :label="t('appearance.buttons')" role="radiogroup" />
    </SettingRow>
    <SettingRow :label="t('appearance.motion.label')" :help="t('appearance.motion.help')">
      <UiTabs v-model="appearance.motion" :options="levels" :label="t('appearance.motion.label')" role="radiogroup" />
    </SettingRow>
    <SettingRow :label="t('appearance.performance')" :help="t('appearance.performance_help')">
      <ToggleSwitch v-model="appearance.performance" :label="t('appearance.performance')" />
    </SettingRow>
  </div>
</template>
