<script setup lang="ts">
import { Ellipsis, ExternalLink, FilePlus, ListRestart, PackageOpen, Pencil, Plus, RefreshCw, Search, SearchX, Trash2, Undo2 } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import FileRow from '../content/FileRow.vue'
import { arrange, undoText } from '../content/list'
import { sourceOf } from '../content/sources'
import UpdatesDialog from '../content/UpdatesDialog.vue'
import { errorCode, errorText, report } from '../errors'
import { commands, type ContentItem, type ContentRequest, type InstallPlan, type PluginServer } from '../ipc/bindings'
import { openServer } from '../shell/dialogs'
import DropCover from '../shell/DropCover.vue'
import { useDrops } from '../shell/drops'
import { isPack } from '../shell/openings'
import { useServers } from '../stores/servers'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import VirtualList from '../ui/VirtualList.vue'

/** Plugins of a server. */
const { server } = defineProps<{ server: PluginServer }>()
const { t } = useI18n()
const router = useRouter()
const servers = useServers()

const search = ref('')
const failure = ref<unknown>()
const updating = ref(false)
const list = computed(() => servers.plugins.get(server.id))
const busy = computed(() => servers.busy.has(server.id))
const shown = computed(() => arrange(list.value?.items ?? [], search.value, 'all', 'name'))
const undoable = computed(() => undoText(list.value?.last, t))

async function load(): Promise<void> {
  try {
    await servers.read(server.id)
    failure.value = undefined
  } catch (error) {
    failure.value = error
  }
}
// The files can be changed from outside at any time.
const refresh = () => void (busy.value || load())
onMounted(() => {
  void load()
  addEventListener('focus', refresh)
})
onBeforeUnmount(() => removeEventListener('focus', refresh))

async function enable(item: ContentItem, on: boolean): Promise<void> {
  // The switch answers at once. If it fails, the real state comes back.
  item.enabled = on
  if (!(await servers.change(server.id, () => commands.enablePlugins(server.id, [item.path], on)))) void load()
}
async function remove(item: ContentItem): Promise<void> {
  if (await servers.change(server.id, () => commands.removePlugins(server.id, [item.path]))) {
    servers.done(server.id, t('content.removed', { name: item.title }))
  }
}

const query = computed(() => ({ server: server.id }))
const add = () => router.push({ name: 'discover', params: { kind: 'plugin' }, query: query.value })
const see = (item: ContentItem, tab: string) =>
  router.push({
    name: 'project',
    params: { source: sourceOf(item.project ?? ''), id: item.project ?? '' },
    query: { ...query.value, tab },
  })
const actions = (item: ContentItem): MenuItem[] => [
  ...(item.project
    ? [
        { label: t('content.page'), icon: ExternalLink, action: () => void see(item, 'about') },
        { label: t('content.other_version'), icon: ListRestart, action: () => void see(item, 'versions') },
      ]
    : []),
  {
    label: t('content.remove'),
    icon: Trash2,
    danger: true,
    separated: Boolean(item.project),
    disabled: busy.value,
    action: () => void remove(item),
  },
]

const check = () => commands.pluginUpdates(server.id)
const plan = (requests: ContentRequest[]) => commands.planPlugins(server.id, requests)
const install = (found: InstallPlan, _world: string | null, text: string) => servers.install(server.id, found, text)

/** A plugin can do anything on the computer, and nobody checked a file that comes from outside. */
const dropped = ref<string[]>([])
const trusting = ref(false)
function receive(files: string[]): void {
  dropped.value = files
  trusting.value = true
}
async function browse(): Promise<void> {
  try {
    const files = await commands.choose('plugin')
    if (files.length) receive(files)
  } catch (error) {
    report(error)
  }
}
async function trust(): Promise<void> {
  trusting.value = false
  const files = dropped.value
  if (await servers.change(server.id, () => commands.importPlugins(server.id, files))) {
    servers.done(server.id, t('content.added', { count: files.length }))
  }
}
const names = computed(() => dropped.value.map((file) => file.split(/[\\/]/).at(-1)).join(', '))
// Modpacks are for the whole window.
const over = useDrops((paths) => {
  const files = paths.filter((path) => !isPack(path))
  if (files.length) receive(files)
})
</script>

<template>
  <section class="relative flex min-h-0 flex-col gap-3" aria-label="Plugins">
    <div class="flex flex-wrap items-center gap-2">
      <label class="field min-w-44 flex-1">
        <Search :size="16" />
        <input v-model="search" type="search" :placeholder="t('state.search')" :aria-label="t('state.search')">
      </label>
      <UiButton icon :aria-label="undoable || t('content.undo')" :title="undoable" :disabled="!undoable || busy" @click="servers.undo(server.id)">
        <Undo2 />
      </UiButton>
      <UiButton :disabled="!list?.items.length || busy" @click="updating = true">
        <RefreshCw /> {{ t('content.updates') }}
      </UiButton>
      <UiButton icon :aria-label="t('content.from_files')" :title="t('content.from_files')" :disabled="busy || Boolean(failure)" @click="browse">
        <FilePlus />
      </UiButton>
      <UiButton @click="add"><Plus /> {{ t('content.add') }}</UiButton>
    </div>

    <div class="files">
      <StateMessage
        v-if="failure && errorCode(failure) === 'not_found'"
        fill
        alert
        :icon="SearchX"
        :title="t('plugins.gone')"
        :text="t('plugins.gone_help')"
      >
        <UiButton @click="openServer(server.id, load)"><Pencil /> {{ t('plugins.edit') }}</UiButton>
      </StateMessage>
      <StateMessage v-else-if="failure" fill alert :icon="SearchX" :title="t('state.failed')" :text="errorText(failure)">
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </StateMessage>
      <div v-else-if="!list" class="grid gap-2 p-3" aria-busy="true">
        <SkeletonBox v-for="i in 4" :key="i" class="h-11" />
      </div>
      <StateMessage v-else-if="!list.items.length" fill :icon="PackageOpen" :title="t('plugins.empty')" :text="t('content.empty_help')" />
      <p v-else-if="!shown.length" class="p-4 text-soft">{{ t('library.nothing') }}</p>
      <VirtualList v-else v-slot="{ item }" :items="shown" :row="58" class="h-full" role="list" aria-label="Plugins">
        <FileRow :key="item.path" :item role="listitem">
          <span class="flex items-center gap-1.5">
            <ToggleSwitch
              :model-value="item.enabled"
              :label="t('content.enabled', { name: item.title })"
              :disabled="busy"
              @update:model-value="enable(item, $event)"
            />
            <UiMenu v-slot="{ toggle, attrs }" :items="actions(item)" :label="t('instance.actions', { name: item.title })">
              <UiButton icon variant="quiet" v-bind="attrs" :aria-label="t('instance.actions', { name: item.title })" @click="toggle">
                <Ellipsis />
              </UiButton>
            </UiMenu>
          </span>
        </FileRow>
      </VirtualList>
    </div>
    <DropCover v-if="over" :text="t('content.drop')" />

    <UpdatesDialog v-model:open="updating" :game="server.game ?? ''" :check :plan :install />
    <UiModal v-model:open="trusting" :title="t('content.trust')">
      <p class="font-semibold text-strong wrap-anywhere">{{ names }}</p>
      <p class="mt-2">{{ t('plugins.trust_help') }}</p>
      <template #actions>
        <UiButton @click="trusting = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="primary" @click="trust">{{ t('content.add') }}</UiButton>
      </template>
    </UiModal>
  </section>
</template>

<style scoped>
.files {
  min-height: 0;
  flex: 1;
  overflow: hidden;
  border-radius: var(--r-card);
  background: var(--surface-2);
}
</style>
