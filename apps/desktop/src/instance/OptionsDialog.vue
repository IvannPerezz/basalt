<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { commands, type InstanceEdit } from '../ipc/bindings'
import JavaPath from '../settings/JavaPath.vue'
import { dialogs } from '../shell/dialogs'
import { useApp } from '../stores/app'
import { useInstances } from '../stores/instances'
import SettingRow from '../settings/SettingRow.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import TabPanel from '../ui/TabPanel.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import GameOptionsForm from './GameOptionsForm.vue'
import IconPicker from './IconPicker.vue'

const { t } = useI18n()
const app = useApp()
const instances = useInstances()

const names = ['general', 'java', 'window', 'hooks'] as const
const tab = ref<(typeof names)[number]>('general')
const tabs = computed(() => names.map((value) => ({ value, label: t(`options.tab.${value}`) })))

const shares = computed(() => app.settings?.share.options || app.settings?.share.resource_packs)

const draft = ref<InstanceEdit>({ name: '', options: {} })
const failure = ref('')
const saving = ref(false)

watch(
  () => dialogs.options.open,
  (open) => {
    const instance = instances.byId(dialogs.options.id)
    if (!open || !instance) return
    const { name, icon = null, group = null, options } = instance
    draft.value = { name, icon, group, options: { ...options } }
    tab.value = 'general'
    failure.value = ''
  },
)

async function save(): Promise<void> {
  saving.value = true
  failure.value = ''
  try {
    await commands.editInstance(dialogs.options.id, draft.value)
    dialogs.options.open = false
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.options.open" wide :title="t('instance.options')">
    <UiTabs v-model="tab" :options="tabs" :label="t('instance.options')" class="mb-5" />
    <form id="options" class="min-h-72" @submit.prevent="save">
      <TabPanel :index="names.indexOf(tab)">
        <div v-if="tab === 'general'" class="grid gap-5">
          <div class="flex items-center gap-4">
            <IconPicker
              :model-value="draft.icon ?? null"
              :name="draft.name"
              @update:model-value="draft.icon = $event"
            />
            <label class="grid flex-1 gap-1.5">
              <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
              <span class="field"><input v-model="draft.name" required maxlength="64"></span>
            </label>
          </div>
          <label class="grid gap-1.5">
            <span class="font-semibold text-strong">{{ t('instance.group') }}</span>
            <span class="field">
              <input
                :value="draft.group"
                maxlength="64"
                list="groups"
                :placeholder="t('library.no_group')"
                @input="draft.group = ($event.target as HTMLInputElement).value || null"
              >
            </span>
            <datalist id="groups"><option v-for="group in instances.groups" :key="group" :value="group" /></datalist>
          </label>
          <SettingRow v-if="shares" :label="t('options.share')" :help="t('options.share_help')">
            <ToggleSwitch
              :model-value="!draft.options.apart"
              :label="t('options.share')"
              @update:model-value="draft.options = { ...draft.options, apart: $event ? null : true }"
            />
          </SettingRow>
        </div>
        <div v-else class="grid gap-6">
          <div v-if="tab === 'java'" class="grid gap-2">
            <h3 class="text-base font-semibold">{{ t('java.executable') }}</h3>
            <JavaPath
              :model-value="draft.options.java ?? null"
              :label="t('java.executable')"
              @update:model-value="draft.options = { ...draft.options, java: $event }"
            />
          </div>
          <GameOptionsForm v-model="draft.options" :general="app.settings?.game ?? {}" :part="tab" />
        </div>
      </TabPanel>
      <p v-if="failure" role="alert" class="mt-4 text-(--danger-text)">{{ failure }}</p>
    </form>
    <template #actions>
      <UiButton @click="dialogs.options.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="options" variant="primary" :loading="saving">{{ t('state.save') }}</UiButton>
    </template>
  </UiModal>
</template>
