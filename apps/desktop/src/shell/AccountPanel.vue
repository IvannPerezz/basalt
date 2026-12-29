<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import AccountButton from '../accounts/AccountButton.vue'

const { t } = useI18n()
</script>

<template>
  <aside class="overflow-y-auto px-4 pt-16 pb-4" :aria-label="t('account.title')">
    <h2 class="mb-2 px-1 text-xs text-soft">{{ t('account.playing_as') }}</h2>
    <AccountButton />
    <!-- Each screen can fill it, see `SidePanel.vue`. -->
    <div id="side-panel" class="mt-6" />
  </aside>
</template>
