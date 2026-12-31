<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { commands, type Cape, type OutfitCape, type SavedSkin, type SkinDetails, type SkinVariant } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import UiChip from '../ui/UiChip.vue'
import UiModal from '../ui/UiModal.vue'
import UiSelect from '../ui/UiSelect.vue'
import UiTabs from '../ui/UiTabs.vue'
import SkinViewer from './SkinViewer.vue'

export interface SkinDraft {
  /** Only if it is already kept. */
  id?: number
  name: string
  variant: SkinVariant
  texture: string
  favorite?: boolean
  group?: string | null
  cape?: OutfitCape
}

/** A skin from all its sides, and what the user can write about it. */
const { draft, capes, wornCape } = defineProps<{
  draft: SkinDraft | undefined
  groups: readonly string[]
  /** Those of the account. */
  capes: readonly Cape[]
  wornCape: string | null
  busy: boolean
}>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ saved: [list: SavedSkin[]]; wear: [draft: SkinDraft] }>()
const { t } = useI18n()

const name = ref('')
const group = ref('')
const variant = ref<SkinVariant>('classic')
/** 'keep', 'none' or the identifier of a cape. */
const cape = ref('keep')
const saving = ref(false)
const problem = ref('')
const variants = computed(() => (['classic', 'slim'] as const).map((value) => ({ value, label: t(`skins.${value}`) })))
const choices = computed(() => {
  const all = [
    { value: 'keep', label: t('skins.any_cape') },
    { value: 'none', label: t('skins.no_cape') },
    ...capes.map(({ id, name }) => ({ value: id, label: name })),
  ]
  // One of another account is not lost when saving.
  return all.some(({ value }) => value === cape.value) ? all : [...all, { value: cape.value, label: t('skins.other_cape') }]
})
const outfitCape = computed<OutfitCape>(() =>
  cape.value === 'keep' || cape.value === 'none' ? { type: cape.value } : { type: 'wear', id: cape.value },
)
const shownCape = computed(() => {
  const id = cape.value === 'keep' ? wornCape : cape.value
  return capes.find((one) => one.id === id)?.texture
})

watch(open, (isOpen) => {
  if (!isOpen || !draft) return
  name.value = draft.name
  group.value = draft.group ?? ''
  variant.value = draft.variant
  cape.value = draft.cape?.type === 'wear' ? draft.cape.id : (draft.cape?.type ?? 'keep')
  problem.value = ''
})
const written = computed<SkinDetails>(() => ({
  name: name.value,
  variant: variant.value,
  favorite: draft?.favorite ?? false,
  group: group.value.trim() || null,
  cape: outfitCape.value,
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
  // What was written about a skin that is kept is not lost. One that is not kept can also be put on.
  if (draft.id !== undefined && !(await save())) return
  emit('wear', { ...draft, ...written.value })
}
</script>

<template>
  <UiModal v-model:open="open" wide :title="t(draft?.id === undefined ? 'skins.add' : 'skins.edit')">
    <form v-if="draft" id="skin" class="flex gap-6" @submit.prevent="saveAndClose">
      <div class="h-88 w-56 flex-none">
        <SkinViewer :texture="draft.texture" :variant :cape="shownCape" :label="t('skins.preview')" />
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
        <div v-if="capes.length || cape !== 'keep'" class="grid justify-items-start gap-1.5">
          <span class="font-semibold text-strong">{{ t('skins.cape') }}</span>
          <UiSelect v-model="cape" :options="choices" :label="t('skins.cape')" />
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
      <UiButton type="submit" form="skin" :disabled="!name.trim() || busy" :loading="saving">{{ t('state.save') }}</UiButton>
      <UiButton variant="primary" :disabled="!name.trim() || saving" :loading="busy" @click="wear">{{ t('skins.wear') }}</UiButton>
    </template>
  </UiModal>
</template>
