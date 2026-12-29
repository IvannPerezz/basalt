<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorText } from '../errors'
import { dialogs } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import IconPicker from './IconPicker.vue'
import { loaderNames } from './loaders'
import VersionFields from './VersionFields.vue'
import { useVersions } from './versions'

const { t } = useI18n()
const router = useRouter()
const instances = useInstances()

const name = ref('')
const icon = ref<string | null>(null)
const versions = useVersions()
const { loader, game, loaderVersion, failure, ready, load } = versions
const creating = ref(false)

const suggested = computed(() => `${loaderNames[loader.value]} ${game.value}`.trim())
watch(
  () => dialogs.create,
  (open) => {
    if (!open) return
    name.value = ''
    icon.value = null
    failure.value = ''
    if (!ready.value) load()
  },
)

async function create(): Promise<void> {
  if (!ready.value || creating.value) return
  creating.value = true
  failure.value = ''
  try {
    const { id } = await instances.create({
      name: name.value.trim() || suggested.value,
      icon: icon.value,
      game: game.value,
      loader: loader.value === 'vanilla' ? null : { kind: loader.value, version: loaderVersion.value },
    })
    dialogs.create = false
    void instances.install(id)
    await router.push({ name: 'instance', params: { id } })
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    creating.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.create" :title="t('create.title')" :origin="dialogs.origin">
    <form id="create" class="grid gap-4" @submit.prevent="create">
      <div class="flex items-center gap-4">
        <IconPicker v-model="icon" :name="name || suggested" />
        <label class="grid flex-1 gap-1.5">
          <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
          <span class="field">
            <input v-model="name" autofocus maxlength="64" :placeholder="suggested">
          </span>
        </label>
      </div>
      <VersionFields :versions />
      <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ failure }}
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </p>
    </form>
    <template #actions>
      <UiButton @click="dialogs.create = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="create" variant="primary" :disabled="!ready" :loading="creating">
        {{ t('create.confirm') }}
      </UiButton>
    </template>
  </UiModal>
</template>
