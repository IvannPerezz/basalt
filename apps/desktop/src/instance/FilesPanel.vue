<script setup lang="ts">
import {
  ChevronRight,
  Ellipsis,
  File as FileIcon,
  FilePlus,
  Folder,
  FolderOpen,
  FolderPlus,
  House,
  Image as ImageIcon,
  Pencil,
  Plus,
  SearchX,
  Trash2,
} from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorCode, errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type FileEntry, type InstanceView } from '../ipc/bindings'
import DropCover from '../shell/DropCover.vue'
import { useDrops } from '../shell/drops'
import { isPack } from '../shell/openings'
import { notify } from '../ui/toasts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import TabPanel from '../ui/TabPanel.vue'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import VirtualList from '../ui/VirtualList.vue'
import { draftKey, drafts, isPicture, join, moveDrafts, parent, places } from './files'
import PictureViewer from './PictureViewer.vue'
import TextEditor from './TextEditor.vue'

const { instance } = defineProps<{ instance: InstanceView }>()
const { t } = useI18n()
const { bytes, date } = useFormat()

const ROW = 44

const list = ref<FileEntry[]>()
/** Folder of the list, which changes when the new list is there. */
const folder = ref('')
const file = ref('')
const failure = ref('')
const picture = ref('')
const viewing = ref(false)
const busy = computed(() => Boolean(instance.activity))
/** Changes with each request, so late answers are ignored. */
let session = 0

async function go(path: string): Promise<void> {
  const mine = ++session
  try {
    const entries = await commands.listFiles(instance.id, path)
    if (mine !== session) return
    list.value = entries
    folder.value = path
    file.value = ''
    failure.value = ''
  } catch (error) {
    if (mine !== session) return
    // The folder is gone: its parent may still be there.
    if (path && errorCode(error) === 'not_found') return go(parent(path))
    failure.value = errorText(error)
  }
}
async function refresh(): Promise<void> {
  const mine = session
  const entries = await commands.listFiles(instance.id, folder.value).catch(() => undefined)
  if (mine !== session) return
  if (entries) list.value = entries
  else if (!file.value) await go(folder.value)
}
const look = () => void refresh()
onMounted(async () => {
  const before = places.get(instance.id)
  await go(before?.folder ?? '')
  if (before?.file && folder.value === before.folder) file.value = before.file
  addEventListener('focus', look)
})
onBeforeUnmount(() => {
  session++
  removeEventListener('focus', look)
})
watch(busy, (now) => now || look())
watch([folder, file], () => places.set(instance.id, { folder: folder.value, file: file.value }))

const crumbs = computed(() => {
  const parts = folder.value ? folder.value.split('/') : []
  return parts.map((name, i) => ({ name, path: parts.slice(0, i + 1).join('/') }))
})
const depth = computed(() => crumbs.value.length + (file.value ? 1 : 0))

function open(entry: FileEntry): void {
  const path = join(folder.value, entry.name)
  if (entry.folder) void go(path)
  else if (isPicture(entry.name)) {
    picture.value = path
    viewing.value = true
  } else file.value = path
}
/** The editor could not show it. */
function refuse(error: unknown): void {
  file.value = ''
  report(error)
}

const about = (entry: FileEntry) =>
  entry.folder ? date.value(entry.modified) : `${bytes(entry.size)} · ${date.value(entry.modified)}`
const unsaved = (entry: FileEntry) => drafts.has(draftKey(instance.id, join(folder.value, entry.name)))

/** What the dialog asks the name for. */
type Naming = { what: 'file' | 'folder' } | { what: 'rename'; entry: FileEntry }
const naming = ref<Naming>({ what: 'file' })
const asking = ref(false)
const name = ref('')
const saving = ref(false)
const problem = ref('')
function ask(what: Naming): void {
  naming.value = what
  name.value = what.what === 'rename' ? what.entry.name : ''
  problem.value = ''
  asking.value = true
}
async function save(): Promise<void> {
  const chosen = name.value.trim()
  if (!chosen) return
  saving.value = true
  problem.value = ''
  const what = naming.value
  try {
    if (what.what === 'rename') {
      const from = join(folder.value, what.entry.name)
      await commands.renameFile(instance.id, from, chosen)
      moveDrafts(instance.id, from, join(folder.value, chosen))
    } else await commands.createFile(instance.id, join(folder.value, chosen), what.what === 'folder')
    asking.value = false
    await refresh()
  } catch (error) {
    // A path that is not safe here is just a name that cannot be used.
    problem.value = errorCode(error) === 'unsafe_path' ? t('error.invalid_input') : errorText(error)
  } finally {
    saving.value = false
  }
}

const removing = ref<FileEntry>()
const confirming = ref(false)
const deleting = ref(false)
async function remove(): Promise<void> {
  if (!removing.value) return
  deleting.value = true
  const path = join(folder.value, removing.value.name)
  try {
    await commands.deleteFile(instance.id, path)
    moveDrafts(instance.id, path)
    notify('success', t('files.removed', { name: removing.value.name }))
  } catch (error) {
    report(error)
  }
  confirming.value = false
  deleting.value = false
  await refresh()
}

// Modpacks are for the whole window.
const over = useDrops((all) => void bring(all.filter((path) => !isPack(path))))
async function bring(files: string[]): Promise<void> {
  if (!files.length || file.value) return
  try {
    await commands.bringFiles(instance.id, folder.value, files)
    notify('success', t('files.brought'))
  } catch (error) {
    report(error)
  }
  await refresh()
}

const news = computed<MenuItem[]>(() => [
  { label: t('files.new_file'), icon: FilePlus, action: () => ask({ what: 'file' }) },
  { label: t('files.new_folder'), icon: FolderPlus, action: () => ask({ what: 'folder' }) },
])
const actions = (entry: FileEntry): MenuItem[] => [
  { label: t('files.rename'), icon: Pencil, disabled: busy.value, action: () => ask({ what: 'rename', entry }) },
  {
    label: t('files.remove'),
    icon: Trash2,
    danger: true,
    separated: true,
    disabled: busy.value,
    action: () => {
      removing.value = entry
      confirming.value = true
    },
  },
]
const title = computed(() =>
  t({ file: 'files.new_file', folder: 'files.new_folder', rename: 'files.rename' }[naming.value.what]),
)
const outside = () =>
  commands.openPlace({ type: 'folder', id: instance.id, path: folder.value }).catch(report)
</script>

<template>
  <section class="relative flex min-h-0 flex-col gap-3" :aria-label="t('files.title')">
    <div class="flex items-center gap-2">
      <nav class="crumbs" :aria-label="t('nav.folder')">
        <UiButton icon variant="quiet" :aria-label="t('files.root')" :title="t('files.root')" @click="go('')">
          <House />
        </UiButton>
        <template v-for="crumb in crumbs" :key="crumb.path">
          <ChevronRight :size="14" class="flex-none text-soft" />
          <UiButton variant="quiet" class="crumb" @click="go(crumb.path)">{{ crumb.name }}</UiButton>
        </template>
        <template v-if="file">
          <ChevronRight :size="14" class="flex-none text-soft" />
          <span class="truncate px-2 font-semibold text-strong" aria-current="page">{{ file.split('/').at(-1) }}</span>
        </template>
      </nav>
      <UiMenu v-if="!file" v-slot="{ toggle, attrs }" :items="news" :label="t('files.new')">
        <UiButton v-bind="attrs" :disabled="busy" @click="toggle"><Plus /> {{ t('files.new') }}</UiButton>
      </UiMenu>
      <UiButton icon :aria-label="t('files.open_folder')" :title="t('files.open_folder')" @click="outside">
        <FolderOpen />
      </UiButton>
    </div>

    <TabPanel :index="depth" role="group" :aria-label="t('files.title')" class="flex min-h-0 flex-1 flex-col">
      <TextEditor
        v-if="file"
        :key="file"
        :instance
        :path="file"
        class="min-h-0 flex-1"
        @refused="refuse"
        @saved="look"
      />
      <div v-else class="list">
        <StateMessage v-if="failure" fill alert :icon="SearchX" :title="t('state.failed')" :text="failure">
          <UiButton @click="go(folder)">{{ t('state.retry') }}</UiButton>
        </StateMessage>
        <div v-else-if="!list" class="grid gap-2 p-3" aria-busy="true">
          <SkeletonBox v-for="i in 5" :key="i" class="h-9" />
        </div>
        <StateMessage v-else-if="!list.length" fill :icon="Folder" :title="t('files.empty')" :text="t('files.empty_help')" />
        <VirtualList v-else :key="folder" v-slot="{ item }" :items="list" :row="ROW" class="h-full">
          <div class="row">
            <button type="button" class="open" @click="open(item)">
              <component
                :is="item.folder ? Folder : isPicture(item.name) ? ImageIcon : FileIcon"
                :size="18"
                class="flex-none"
                :class="item.folder ? 'text-accent-text' : 'text-soft'"
              />
              <span class="truncate font-semibold text-strong">{{ item.name }}</span>
              <span v-if="unsaved(item)" class="unsaved">{{ t('files.unsaved') }}</span>
              <span class="about">{{ about(item) }}</span>
            </button>
            <UiMenu
              :key="item.name"
              v-slot="{ toggle, attrs }"
              :items="actions(item)"
              :label="t('instance.actions', { name: item.name })"
            >
              <UiButton
                icon
                variant="quiet"
                v-bind="attrs"
                :aria-label="t('instance.actions', { name: item.name })"
                @click="toggle"
              >
                <Ellipsis />
              </UiButton>
            </UiMenu>
          </div>
        </VirtualList>
      </div>
    </TabPanel>

    <DropCover v-if="over && !file" :text="t('files.drop')" />
    <PictureViewer v-model:open="viewing" :instance="instance.id" :path="picture" :title="picture.split('/').at(-1) ?? ''" />

    <UiModal v-model:open="asking" :title="title">
      <form id="file-name" @submit.prevent="save">
        <label class="grid gap-1.5">
          <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
          <span class="field" :class="{ invalid: problem }">
            <input v-model="name" autofocus required maxlength="200" spellcheck="false" autocomplete="off">
          </span>
        </label>
        <p v-if="problem" role="alert" class="mt-2 text-(--danger-text)">{{ problem }}</p>
      </form>
      <template #actions>
        <UiButton @click="asking = false">{{ t('state.cancel') }}</UiButton>
        <UiButton type="submit" form="file-name" variant="primary" :disabled="!name.trim()" :loading="saving">
          {{ t('state.save') }}
        </UiButton>
      </template>
    </UiModal>
    <UiModal v-model:open="confirming" :title="t('files.remove_title', { name: removing?.name ?? '' })">
      <p>{{ t(removing?.folder ? 'files.remove_folder' : 'files.remove_help') }}</p>
      <template #actions>
        <UiButton autofocus @click="confirming = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="danger" :loading="deleting" @click="remove">{{ t('files.remove') }}</UiButton>
      </template>
    </UiModal>
  </section>
</template>

<style scoped>
.crumbs {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  gap: 2px;
}
.crumb {
  min-width: 0;
  flex: 0 1 auto;
  overflow: hidden;
  padding: 0 10px;
}
.list {
  min-height: 0;
  flex: 1;
  overflow: hidden;
  border-radius: var(--r-card);
  background: var(--surface-2);
}
/* The rows never need more than the width of the list. */
.list :deep(.min-w-max) {
  min-width: 0;
}
.row {
  display: flex;
  height: 44px;
  align-items: center;
  padding-right: 8px;
}
.row:hover {
  background: var(--plain);
}
.open {
  display: flex;
  height: 100%;
  min-width: 0;
  flex: 1;
  align-items: center;
  gap: 12px;
  padding: 0 14px;
  text-align: left;
}
.open:focus-visible {
  outline-offset: -2px;
}
.about {
  margin-left: auto;
  flex: none;
  color: var(--text-soft);
  font-size: 12px;
}
.unsaved {
  flex: none;
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  color: var(--warn-text);
  font-size: 12px;
  font-weight: 600;
}
</style>
