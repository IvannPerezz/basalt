<script setup lang="ts">
import { Archive, FolderOpen, RotateCcw } from '@lucide/vue'
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type Backup } from '../ipc/bindings'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Backups of the worlds of an instance. Each one comes back as another world. */
const { instance, busy } = defineProps<{ instance: string; busy: boolean }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ restored: [] }>()
const { t } = useI18n()
const { bytes, ago } = useFormat()

const list = ref<Backup[]>()
const failure = ref('')
const working = ref('')

watch(open, async (isOpen) => {
  if (!isOpen) return
  list.value = undefined
  failure.value = ''
  try {
    list.value = await commands.backups(instance)
  } catch (error) {
    failure.value = errorText(error)
  }
})
async function restore(file: string): Promise<void> {
  working.value = file
  failure.value = ''
  try {
    const name = await commands.restoreBackup(instance, file)
    open.value = false
    notify('success', t('worlds.restored', { name }))
    emit('restored')
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    working.value = ''
  }
}
const folder = () => commands.openPlace({ type: 'folder', id: instance, path: 'backups' }).catch(report)
</script>

<template>
  <UiModal v-model:open="open" :title="t('worlds.backups')">
    <div v-if="!list && !failure" class="grid gap-2" aria-busy="true"><SkeletonBox v-for="i in 2" :key="i" class="h-12" /></div>
    <StateMessage v-else-if="list && !list.length" :icon="Archive" :title="t('worlds.no_backups')" :text="t('worlds.no_backups_help')" />
    <template v-else-if="list">
      <p class="mb-3">{{ t('worlds.restore_help') }}</p>
      <ul class="grid gap-1">
        <li v-for="one in list" :key="one.file" class="flex items-center gap-3 py-1.5">
          <div class="min-w-0 flex-1">
            <p class="truncate font-semibold text-strong" :title="one.file">{{ one.file }}</p>
            <p class="text-xs text-soft">{{ ago(one.modified) }} · {{ bytes(one.size) }}</p>
          </div>
          <UiButton
            :disabled="busy || (working !== '' && working !== one.file)"
            :loading="working === one.file"
            :aria-label="t('worlds.restore_of', { name: one.file })"
            @click="restore(one.file)"
          >
            <RotateCcw /> {{ t('worlds.restore') }}
          </UiButton>
        </li>
      </ul>
    </template>
    <p v-if="failure" role="alert" class="mt-3 text-(--danger-text)">{{ failure }}</p>
    <template v-if="list?.length" #actions>
      <UiButton @click="folder"><FolderOpen /> {{ t('instance.folder') }}</UiButton>
    </template>
  </UiModal>
</template>
