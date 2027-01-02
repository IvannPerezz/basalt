<script setup lang="ts">
import { watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { dialogs } from '../shell/dialogs'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import OtherLaunchers from './OtherLaunchers.vue'
import { useOthers } from './others'

/** Brings instances of other launchers. */
const { t } = useI18n()
const router = useRouter()
const others = useOthers(false)
const { step, chosen, ready } = others

watch(
  () => dialogs.import,
  (open) => open && void others.start(),
)
function bring(): void {
  others.bring()
  dialogs.import = false
  void router.push({ name: 'library' })
}
</script>

<template>
  <UiModal v-model:open="dialogs.import" :title="t('other.title')" :origin="dialogs.origin">
    <OtherLaunchers :others />
    <template #actions>
      <template v-if="step === 'from'">
        <UiButton @click="dialogs.import = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="primary" :disabled="!ready" @click="others.goOn">{{ t('other.next') }}</UiButton>
      </template>
      <template v-else>
        <UiButton @click="step = 'from'">{{ t('other.back') }}</UiButton>
        <UiButton variant="primary" :disabled="!ready" @click="bring">{{ t('other.bring', chosen.length) }}</UiButton>
      </template>
    </template>
  </UiModal>
</template>
