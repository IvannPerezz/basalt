<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { useFormat } from '../format'
import { commands, type DataMove } from '../ipc/bindings'
import { useInstances } from '../stores/instances'
import ProgressBar from '../ui/ProgressBar.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Moves the data to the folder that was just chosen. At the end the app starts again. */
const { plan } = defineProps<{ plan: DataMove | undefined }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const { bytes } = useFormat()
const instances = useInstances()
const moving = ref(false)
const failure = ref('')
const progress = computed(() => (plan ? instances.taskProgress(plan.task) : 0))
watch(open, (isOpen) => isOpen && (failure.value = ''))

/** It does not close in the middle. */
const shown = computed({
  get: () => open.value,
  set: (value) => (open.value = value || moving.value),
})
async function move(): Promise<void> {
  moving.value = true
  failure.value = ''
  try {
    await commands.moveData()
  } catch (error) {
    failure.value = errorText(error)
    moving.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="shown" :title="t('storage.move_title')">
    <template v-if="plan">
      <p class="path">{{ plan.path }}</p>
      <p class="mt-3">{{ t('storage.move_help', { size: bytes(plan.size) }) }}</p>
      <ProgressBar v-if="moving" :value="progress" :label="t('storage.move_title')" class="mt-5" />
      <p v-if="failure" role="alert" class="mt-3 text-(--danger-text)">{{ failure }}</p>
    </template>
    <template #actions>
      <UiButton :disabled="moving" @click="open = false">{{ t('state.cancel') }}</UiButton>
      <!-- After a failure the folder has to be chosen again. -->
      <UiButton v-if="!failure" variant="primary" :loading="moving" @click="move">{{ t('storage.move') }}</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.path {
  overflow-wrap: anywhere;
  font-weight: 600;
  color: var(--text-strong);
}
</style>
