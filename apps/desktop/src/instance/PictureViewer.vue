<script setup lang="ts">
import { ChevronLeft, ChevronRight, Copy, FolderOpen, Trash2 } from '@lucide/vue'
import { onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands } from '../ipc/bindings'
import { notify } from '../ui/toasts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import { parent } from './files'

/** Shows a PNG of an instance. With `many`, the arrows go to the ones next to it. */
const { instance, path, many = false, origin = null } = defineProps<{
  instance: string
  path: string
  title: string
  origin?: HTMLElement | null
  many?: boolean
  removable?: boolean
}>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ step: [by: 1 | -1]; remove: [] }>()
const { t } = useI18n()

const source = ref('')
const failure = ref('')

watch(
  () => [open.value, instance, path] as const,
  async ([isOpen]) => {
    // It stays while the dialog leaves.
    if (!isOpen) return
    source.value = ''
    failure.value = ''
    const wanted = path
    try {
      const picture = await commands.readPicture(instance, wanted, false)
      if (wanted === path) source.value = picture
    } catch (error) {
      if (wanted === path) failure.value = errorText(error)
    }
  },
)

function key(event: KeyboardEvent): void {
  if (event.key === 'ArrowLeft') emit('step', -1)
  else if (event.key === 'ArrowRight') emit('step', 1)
}
watch(open, (isOpen) => {
  removeEventListener('keydown', key)
  if (isOpen && many) addEventListener('keydown', key)
})
onBeforeUnmount(() => removeEventListener('keydown', key))

async function copy(): Promise<void> {
  try {
    const bytes = Uint8Array.from(atob(source.value.slice(source.value.indexOf(',') + 1)), (c) => c.charCodeAt(0))
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': new Blob([bytes], { type: 'image/png' }) })])
    notify('success', t('screenshots.copied'))
  } catch (error) {
    report(error)
  }
}
const folder = () => commands.openPlace({ type: 'folder', id: instance, path: parent(path) }).catch(report)
</script>

<template>
  <UiModal v-model:open="open" full :title :origin>
    <div class="stage">
      <p v-if="failure" role="alert" class="text-(--danger-text)">{{ failure }}</p>
      <SkeletonBox v-else-if="!source" class="h-full w-full" />
      <img v-else :src="source" :alt="title">
    </div>
    <template #actions>
      <div v-if="many" class="mr-auto flex gap-2">
        <UiButton icon :aria-label="t('screenshots.previous')" @click="emit('step', -1)"><ChevronLeft /></UiButton>
        <UiButton icon :aria-label="t('screenshots.next')" @click="emit('step', 1)"><ChevronRight /></UiButton>
      </div>
      <UiButton v-if="removable" variant="danger" @click="emit('remove')"><Trash2 /> {{ t('files.remove') }}</UiButton>
      <UiButton @click="folder"><FolderOpen /> {{ t('files.open_folder') }}</UiButton>
      <UiButton autofocus :disabled="!source" @click="copy"><Copy /> {{ t('state.copy') }}</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.stage {
  display: grid;
  height: calc(100vh - 260px);
  overflow: hidden;
  border-radius: var(--r-area);
  place-items: center;
}
.stage img {
  width: 100%;
  height: 100%;
  min-height: 0;
  object-fit: contain;
}
</style>
