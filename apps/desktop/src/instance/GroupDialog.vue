<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { dialogs } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Asks for the name of a new group and puts the instance there. */
const { t } = useI18n()
const instances = useInstances()
const name = ref('')
const saving = ref(false)
const valid = computed(() => name.value.trim() !== '')

watch(
  () => dialogs.group.open,
  (open) => {
    if (open) name.value = ''
  },
)

async function save(): Promise<void> {
  if (!valid.value) return
  saving.value = true
  if (await instances.setGroup(dialogs.group.id, name.value)) dialogs.group.open = false
  saving.value = false
}
</script>

<template>
  <UiModal v-model:open="dialogs.group.open" :title="t('group.new_title')">
    <form id="group" @submit.prevent="save">
      <label class="grid gap-1.5">
        <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
        <span class="field"><input v-model="name" autofocus required maxlength="64"></span>
      </label>
    </form>
    <template #actions>
      <UiButton @click="dialogs.group.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="group" variant="primary" :disabled="!valid" :loading="saving">
        {{ t('state.save') }}
      </UiButton>
    </template>
  </UiModal>
</template>
