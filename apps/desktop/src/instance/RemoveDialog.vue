<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'

import { errorText } from '../errors'
import { commands } from '../ipc/bindings'
import { dialogs } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const instances = useInstances()
/** Kept while the dialog leaves, when the instance no longer exists. */
const name = ref('')
const failure = ref('')
const removing = ref(false)

watch(
  () => dialogs.remove.open,
  (open) => {
    if (!open) return
    name.value = instances.byId(dialogs.remove.id)?.name ?? ''
    failure.value = ''
  },
)

async function remove(): Promise<void> {
  const { id } = dialogs.remove
  removing.value = true
  failure.value = ''
  try {
    await commands.deleteInstance(id)
    dialogs.remove.open = false
    notify('success', t('instance.removed', { name: name.value }))
    if (route.name === 'instance' && route.params.id === id) await router.replace({ name: 'library' })
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    removing.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.remove.open" :title="t('instance.remove_title', { name })">
    <p>{{ t('instance.remove_help') }}</p>
    <p v-if="failure" role="alert" class="mt-3 text-(--danger-text)">{{ failure }}</p>
    <template #actions>
      <UiButton autofocus @click="dialogs.remove.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton variant="danger" :loading="removing" @click="remove">{{ t('instance.remove') }}</UiButton>
    </template>
  </UiModal>
</template>
