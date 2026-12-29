<script setup lang="ts">
import { FolderOpen } from '@lucide/vue'
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import type { Choice } from '../instance/PickList.vue'
import VersionPicker from '../instance/VersionPicker.vue'
import { commands, type Software } from '../ipc/bindings'
import { dialogs } from '../shell/dialogs'
import { useServers } from '../stores/servers'
import CollapseBox from '../ui/CollapseBox.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiSelect from '../ui/UiSelect.vue'
import { isProxy, SOFTWARE, softwareNames } from './software'

/** Registers the folder of a server, or changes what is known about one. */
const { t } = useI18n()
const servers = useServers()

const form = reactive({ name: '', folder: '', plugins: '', software: 'paper' as Software, game: '' })
/** It was not clear what the folder has, so the user must look. */
const unsure = ref(false)
const problem = ref('')
const saving = ref(false)
const games = ref<string[]>([])
const choices = computed<Choice[]>(() =>
  // The version of the server may be missing from the list without connection.
  [...new Set([...(form.game && !games.value.includes(form.game) ? [form.game] : []), ...games.value])].map((value) => ({
    value,
  })),
)
const software = SOFTWARE.map((value) => ({ value, label: softwareNames[value] }))
const editing = computed(() => servers.byId(dialogs.server.id))
const ready = computed(
  () => Boolean(form.name.trim() && form.folder && form.plugins) && (isProxy(form.software) || Boolean(form.game)),
)

watch(
  () => dialogs.server.open,
  async (open) => {
    if (!open) return
    const { name = '', folder = '', plugins = '', software: kind = 'paper', game } = editing.value ?? {}
    Object.assign(form, { name, folder, plugins, software: kind, game: game ?? '' })
    problem.value = ''
    unsure.value = false
    if (games.value.length) return
    try {
      games.value = (await commands.gameVersions()).filter((one) => one.kind === 'release').map((one) => one.id)
    } catch (error) {
      console.warn(error)
    }
  },
)

async function ask(): Promise<string | undefined> {
  try {
    return (await commands.choose('folder'))[0]
  } catch (error) {
    report(error)
    return undefined
  }
}
async function browse(): Promise<void> {
  const folder = await ask()
  if (!folder) return
  problem.value = ''
  try {
    const { name, plugins, software: kind, game } = await commands.guessServer(folder)
    Object.assign(form, { folder, plugins, name: form.name || name })
    if (kind) form.software = kind
    form.game = game ?? ''
    unsure.value = !kind || (!game && !isProxy(kind))
  } catch (error) {
    problem.value = errorText(error)
  }
}
async function browsePlugins(): Promise<void> {
  form.plugins = (await ask()) ?? form.plugins
}

async function save(): Promise<void> {
  saving.value = true
  problem.value = ''
  try {
    const game = isProxy(form.software) ? null : form.game
    const server = await servers.save(editing.value?.id ?? null, { ...form, game })
    dialogs.server.open = false
    dialogs.server.done?.(server.id)
  } catch (error) {
    problem.value = errorText(error)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.server.open" :title="t(editing ? 'plugins.edit' : 'plugins.add')">
    <form id="plugin-server" class="grid grid-cols-[minmax(0,1fr)] gap-4" @submit.prevent="save">
      <div class="place">
        <div class="min-w-0 flex-1">
          <p class="font-semibold text-strong">{{ t('plugins.folder') }}</p>
          <p class="truncate text-xs text-soft" :title="form.folder">{{ form.folder || t('plugins.folder_help') }}</p>
        </div>
        <UiButton autofocus @click="browse"><FolderOpen /> {{ t('plugins.choose') }}</UiButton>
      </div>
      <CollapseBox :open="Boolean(form.folder)">
        <div class="grid grid-cols-[minmax(0,1fr)] gap-4">
          <p v-if="unsure" role="status" class="text-(--warn-text)">{{ t('plugins.unsure') }}</p>
          <label class="grid gap-1.5">
            <span class="font-semibold text-strong">{{ t('servers.name') }}</span>
            <span class="field"><input v-model="form.name" maxlength="64"></span>
          </label>
          <div class="flex items-center justify-between gap-4">
            <span class="font-semibold text-strong">{{ t('plugins.software') }}</span>
            <UiSelect v-model="form.software" :options="software" :label="t('plugins.software')" />
          </div>
          <VersionPicker
            v-if="!isProxy(form.software)"
            v-model="form.game"
            :choices
            :label="t('discover.version')"
            :empty="t('plugins.no_game')"
          />
          <div class="place">
            <div class="min-w-0 flex-1">
              <p class="font-semibold text-strong">{{ t('plugins.where') }}</p>
              <p class="truncate text-xs text-soft" :title="form.plugins">{{ form.plugins }}</p>
            </div>
            <UiButton @click="browsePlugins">{{ t('plugins.change') }}</UiButton>
          </div>
        </div>
      </CollapseBox>
      <p v-if="problem" role="alert" class="text-(--danger-text)">{{ problem }}</p>
    </form>
    <template #actions>
      <UiButton @click="dialogs.server.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="plugin-server" variant="primary" :disabled="!ready" :loading="saving">
        {{ t(editing ? 'state.save' : 'content.add') }}
      </UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.place {
  display: flex;
  align-items: center;
  gap: 16px;
}
</style>
