<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { language } from '../i18n'
import UiTabs from '../ui/UiTabs.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const options = computed(
  () =>
    [
      { value: 'system', label: t('appearance.theme.system') },
      // Each language in its own language.
      { value: 'es', label: 'Español' },
      { value: 'en', label: 'English' },
    ] as const,
)
</script>

<template>
  <SettingRow :label="t('settings.language')">
    <UiTabs v-model="language" :options :label="t('settings.language')" role="radiogroup" />
  </SettingRow>
</template>
