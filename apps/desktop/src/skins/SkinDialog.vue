<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { commands, type SavedSkin, type SkinDetails, type SkinVariant } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import UiChip from '../ui/UiChip.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import SkinViewer from './SkinViewer.vue'
import { same, type Outfit } from './wardrobe'

export interface SkinDraft {
  /** Only if it is already kept. */
  id?: number
  name: string
  variant: SkinVariant
  texture: string
  group?: string | null
}

/** A skin from all its sides, and what the user can write about it. */
const { draft, cape, worn } = defineProps<{
  draft: SkinDraft | undefined
  groups: readonly string[]
  /** The one that the account wears. */
  cape?: string | null | undefined
  /** What the account already has on. */
  worn: Outfit | undefined
  busy: boolean
}>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ saved: [list: SavedSkin[]]; wear: [draft: SkinDraft] }>()
const { t } = useI18n()

const name = ref('')
const group = ref('')
const variant = ref<SkinVariant>('classic')
const saving = ref(false)
const problem = ref('')
const isWorn = computed(() => draft !== undefined && same({ texture: draft.texture, variant: variant.value }, worn))
const variants = computed(() => (['classic', 'slim'] as const).map((value) => ({ value, label: t(`skins.${value}`) })))

watch(open, (isOpen) => {
  if (!isOpen || !draft) return
  name.value = draft.name
  group.value = draft.group ?? ''
  variant.value = draft.variant
  problem.value = ''
})
const written = computed<SkinDetails>(() => ({
  name: name.value,
  variant: variant.value,
  group: group.value.trim() || null,
}))
async function save(): Promise<boolean> {
  if (!draft || !name.value.trim()) return false
  saving.value = true
  problem.value = ''
  try {
    const list = draft.id === undefined ? await commands.addSkin(written.value, draft.texture) : await commands.editSkin(draft.id, written.value)
    emit('saved', list)
    return true
  } catch (error) {
    problem.value = errorText(error)
    return false
  } finally {
    saving.value = false
  }
}
async function saveAndClose(): Promise<void> {
  if (await save()) open.value = false
}
async function wear(): Promise<void> {
  if (!draft) return
  const wanted = { ...draft, ...written.value }
  // It is also kept: what was written is not lost.
  if (await save()) emit('wear', wanted)
}
</script>

<template>
  <UiModal v-model:open="open" wide :title="t(draft?.id === undefined ? 'skins.add' : 'skins.edit')">
    <form v-if="draft" id="skin" class="flex gap-6" @submit.prevent="saveAndClose">
      <div class="h-88 w-56 flex-none">
        <SkinViewer :texture="draft.texture" :variant :cape :label="t('skins.preview')" />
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
        <div class="grid gap-1.5">
          <label class="grid gap-1.5">
            <span class="font-semibold text-strong">{{ t('skins.group') }}</span>
            <span class="field"><input v-model="group" maxlength="64" autocomplete="off" :placeholder="t('skins.group_help')"></span>
          </label>
          <div v-if="groups.length" class="flex flex-wrap gap-1.5">
            <UiChip v-for="one in groups" :key="one" :model-value="group.trim() === one" @update:model-value="group = $event ? one : ''">{{ one }}</UiChip>
          </div>
        </div>
        <p v-if="problem" role="alert" class="text-(--danger-text)">{{ problem }}</p>
      </div>
    </form>
    <template #actions>
      <UiButton type="submit" form="skin" :variant="isWorn ? 'primary' : 'plain'" :disabled="!name.trim() || busy" :loading="saving">{{ t('state.save') }}</UiButton>
      <UiButton v-if="!isWorn" variant="primary" :disabled="!name.trim() || saving" :loading="busy" @click="wear">{{ t('skins.wear') }}</UiButton>
    </template>
  </UiModal>
</template>
