<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { commands } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** The data is in a folder that is not there, for example in a disk that is not connected. */
const { t } = useI18n()
const folder = ref('')
const open = ref(false)

onMounted(async () => {
  folder.value = (await commands.missingDataFolder()) ?? ''
  open.value = !!folder.value
})
const find = (forget: boolean) => commands.findDataFolder(forget).catch(report)
</script>

<template>
  <UiModal v-model:open="open" :title="t('storage.missing_title')">
    <p class="font-semibold text-strong wrap-anywhere">{{ folder }}</p>
    <p class="mt-3">{{ t('storage.missing_help') }}</p>
    <template #actions>
      <UiButton @click="find(true)">{{ t('storage.use_usual') }}</UiButton>
      <UiButton variant="primary" autofocus @click="find(false)">{{ t('state.retry') }}</UiButton>
    </template>
  </UiModal>
</template>
