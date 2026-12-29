<script setup lang="ts">
import { Copy, ExternalLink, Trash2 } from '@lucide/vue'
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type LogPlace, type SharedLog } from '../ipc/bindings'
import CollapseBox from '../ui/CollapseBox.vue'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Sends a log to mclo.gs after explaining it. Without a file, it is the output of the game. */
const { instance, log } = defineProps<{ instance: string; log: LogPlace | null }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()

const shared = ref<SharedLog>()
const failure = ref('')
const working = ref(false)
watch(open, (isOpen) => {
  if (!isOpen) return
  shared.value = undefined
  failure.value = ''
})

async function attempt(action: () => Promise<void>): Promise<void> {
  working.value = true
  failure.value = ''
  try {
    await action()
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    working.value = false
  }
}
const send = () =>
  attempt(async () => {
    shared.value = await commands.shareLog(instance, log)
  })
const remove = () =>
  attempt(async () => {
    if (!shared.value) return
    await commands.unshareLog(shared.value.id)
    open.value = false
    notify('success', t('logs.unshared'))
  })
async function copy(): Promise<void> {
  try {
    await navigator.clipboard.writeText(shared.value?.url ?? '')
    notify('success', t('logs.link_copied'))
  } catch (error) {
    report(error)
  }
}
const visit = () => commands.openPlace({ type: 'page', url: shared.value?.url ?? '' }).catch(report)
</script>

<template>
  <UiModal v-model:open="open" :title="t('logs.share')">
    <CollapseBox :open="!shared">
      <p>{{ t('logs.share_help') }}</p>
      <p class="mt-2 text-soft">{{ t('logs.share_hidden') }}</p>
    </CollapseBox>
    <CollapseBox :open="Boolean(shared)">
      <div class="flex items-center gap-2">
        <span class="field min-w-0 flex-1"><input :value="shared?.url" readonly :aria-label="t('logs.link')"></span>
        <UiButton icon :aria-label="t('logs.copy_link')" :title="t('logs.copy_link')" @click="copy"><Copy /></UiButton>
        <UiButton icon :aria-label="t('logs.open_link')" :title="t('logs.open_link')" @click="visit"><ExternalLink /></UiButton>
      </div>
      <p class="mt-2 text-soft">{{ t('logs.unshare_help') }}</p>
    </CollapseBox>
    <p v-if="failure" role="alert" class="mt-3 text-(--danger-text)">{{ failure }}</p>
    <template #actions>
      <template v-if="shared">
        <UiButton :loading="working" @click="remove"><Trash2 /> {{ t('logs.unshare') }}</UiButton>
        <UiButton variant="primary" @click="open = false">{{ t('state.done') }}</UiButton>
      </template>
      <template v-else>
        <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="primary" :loading="working" @click="send">{{ t('logs.send') }}</UiButton>
      </template>
    </template>
  </UiModal>
</template>
