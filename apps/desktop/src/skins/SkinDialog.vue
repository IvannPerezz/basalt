<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { commands, type SavedSkin, type SkinVariant } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import SkinViewer from './SkinViewer.vue'

export interface SkinDraft {
  /** Only if it is already kept. */
  id?: number
  name: string
  variant: SkinVariant
  texture: string
}

/** Name and arms of a skin that is kept, or is going to be. */
const { draft } = defineProps<{ draft: SkinDraft | undefined }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ saved: [list: SavedSkin[], draft: SkinDraft] }>()
const { t } = useI18n()

const name = ref('')
const variant = ref<SkinVariant>('classic')
const saving = ref(false)
const problem = ref('')
const variants = computed(() => (['classic', 'slim'] as const).map((value) => ({ value, label: t(`skins.${value}`) })))

watch(open, (isOpen) => {
  if (!isOpen || !draft) return
  name.value = draft.name
  variant.value = draft.variant
  problem.value = ''
})
async function save(): Promise<void> {
  if (!draft || !name.value.trim()) return
  saving.value = true
  problem.value = ''
  try {
    const list = draft.id === undefined
      ? await commands.addSkin(name.value, variant.value, draft.texture)
      : await commands.editSkin(draft.id, name.value, variant.value)
    emit('saved', list, { ...draft, name: name.value, variant: variant.value })
    open.value = false
  } catch (error) {
    problem.value = errorText(error)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="open" :title="t(draft?.id === undefined ? 'skins.add' : 'skins.edit')">
    <form v-if="draft" id="skin" class="flex gap-5" @submit.prevent="save">
      <div class="h-64 w-40 flex-none">
        <SkinViewer :texture="draft.texture" :variant :label="name" />
      </div>
      <div class="grid min-w-0 flex-1 content-center gap-4">
        <label class="grid gap-1.5">
          <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
          <span class="field"><input v-model="name" autofocus required maxlength="64" autocomplete="off"></span>
        </label>
        <div class="grid gap-1.5">
          <span class="font-semibold text-strong">{{ t('skins.arms') }}</span>
          <UiTabs v-model="variant" :options="variants" :label="t('skins.arms')" role="radiogroup" separate />
        </div>
        <p v-if="problem" role="alert" class="text-(--danger-text)">{{ problem }}</p>
      </div>
    </form>
    <template #actions>
      <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="skin" variant="primary" :disabled="!name.trim()" :loading="saving">
        {{ t('state.save') }}
      </UiButton>
    </template>
  </UiModal>
</template>
