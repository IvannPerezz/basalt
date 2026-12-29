<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorCode, errorText } from '../errors'
import { commands, type SkinFile } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Finds the skin of another player by their name. */
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ found: [skin: SkinFile] }>()
const { t } = useI18n()
const name = ref('')
const looking = ref(false)
const problem = ref('')

watch(open, (isOpen) => {
  if (!isOpen) return
  name.value = ''
  problem.value = ''
})
async function find(): Promise<void> {
  if (!name.value.trim() || looking.value) return
  looking.value = true
  problem.value = ''
  try {
    const skin = await commands.playerSkin(name.value)
    if (!open.value) return
    open.value = false
    emit('found', skin)
  } catch (error) {
    const nobody = ['not_found', 'invalid_input'].includes(errorCode(error))
    problem.value = nobody ? t('skins.nobody') : errorText(error)
  } finally {
    looking.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="open" :title="t('skins.of_player')">
    <form id="player" @submit.prevent="find">
      <label class="grid gap-1.5">
        <span class="font-semibold text-strong">{{ t('skins.player') }}</span>
        <span class="field" :class="{ invalid: problem }">
          <input v-model="name" autofocus required maxlength="25" spellcheck="false" autocomplete="off">
        </span>
      </label>
      <p v-if="problem" role="alert" class="mt-2 text-(--danger-text)">{{ problem }}</p>
    </form>
    <template #actions>
      <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="player" variant="primary" :disabled="!name.trim()" :loading="looking">
        {{ t('state.search') }}
      </UiButton>
    </template>
  </UiModal>
</template>
