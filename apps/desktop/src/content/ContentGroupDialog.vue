<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Asks for the group of some files: one that exists, a new one or none. */
const { groups, save } = defineProps<{
  groups: readonly string[]
  /** Whether some of the files are in a group now. */
  grouped: boolean
  save: (name: string | null) => Promise<boolean>
}>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const name = ref('')
const saving = ref(false)

watch(open, (isOpen) => {
  if (isOpen) name.value = ''
})
async function choose(chosen: string | null): Promise<void> {
  if (saving.value) return
  saving.value = true
  if (await save(chosen)) open.value = false
  saving.value = false
}
</script>

<template>
  <UiModal v-model:open="open" :title="t('group.title')">
    <div v-if="groups.length" class="mb-4 flex flex-wrap gap-2">
      <UiButton v-for="group in groups" :key="group" :disabled="saving" @click="choose(group)">
        <span class="max-w-60 truncate">{{ group }}</span>
      </UiButton>
    </div>
    <form id="content-group" @submit.prevent="name.trim() && choose(name)">
      <label class="grid gap-1.5">
        <span class="font-semibold text-strong">{{ t('group.new_title') }}</span>
        <span class="field"><input v-model="name" autofocus maxlength="64" autocomplete="off"></span>
      </label>
    </form>
    <template #actions>
      <UiButton v-if="grouped" class="mr-auto" :disabled="saving" @click="choose(null)">{{ t('group.leave') }}</UiButton>
      <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="content-group" variant="primary" :disabled="!name.trim()" :loading="saving">
        {{ t('state.save') }}
      </UiButton>
    </template>
  </UiModal>
</template>
