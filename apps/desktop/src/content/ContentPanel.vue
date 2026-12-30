<script setup lang="ts">
import {
  Ellipsis,
  ExternalLink,
  FilePlus,
  FolderOpen,
  ListRestart,
  Layers,
  Lock,
  LockOpen,
  Package,
  PackageOpen,
  Plus,
  RefreshCw,
  Search,
  SearchX,
  Trash2,
  Undo2,
} from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorCode, errorText, report } from '../errors'
import { commands, type ContentItem, type ContentRequest, type InstallPlan, type InstanceView } from '../ipc/bindings'
import { remembered } from '../remembered'
import { useContent } from '../stores/content'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import UiSelect from '../ui/UiSelect.vue'
import UiTabs from '../ui/UiTabs.vue'
import VirtualList from '../ui/VirtualList.vue'
import { sourceOf } from './sources'
import { KINDS, type Kind } from './kinds'
import DropCover from '../shell/DropCover.vue'
import { useDrops } from '../shell/drops'
import { isPack } from '../shell/openings'
import ContentGroupDialog from './ContentGroupDialog.vue'
import FileRow from './FileRow.vue'
import { arrange, groupsOf, ORDERS, pick, undoText } from './list'
import UpdatesDialog from './UpdatesDialog.vue'

const { instance } = defineProps<{ instance: InstanceView }>()
const { t } = useI18n()
const router = useRouter()
const content = useContent()

const ROW = 58
const kind = ref<Kind>('mod')
const search = ref('')
const order = remembered('content-order', ORDERS)
const state = ref<'all' | 'on' | 'off'>('all')
const failure = ref('')
const updating = ref(false)

const list = computed(() => content.lists.get(instance.id))
const busy = computed(() => Boolean(instance.activity))
const kinds = computed(() =>
  KINDS.map((value) => {
    const count = list.value?.items.filter((item) => item.kind === value).length ?? 0
    return { value, label: count ? `${t(`kind.${value}`)} · ${count}` : t(`kind.${value}`) }
  }),
)
const orders = computed(() => ORDERS.map((value) => ({ value, label: t(`content.order.${value}`) })))
const states = computed(() =>
  (['all', 'on', 'off'] as const).map((value) => ({ value, label: t(`content.state.${value}`) })),
)
const mine = computed(() => list.value?.items.filter((item) => item.kind === kind.value) ?? [])
const groups = computed(() => groupsOf(mine.value))
const group = ref('')
/** Its last file may have left it. */
const inGroup = computed({
  get: () => (groups.value.includes(group.value) ? group.value : ''),
  set: (name) => (group.value = name),
})
const groupOptions = computed(() => [
  { value: '', label: t('group.all') },
  ...groups.value.map((value) => ({ value, label: value })),
])
const shown = computed(() => arrange(mine.value, search.value, state.value, order.value, inGroup.value))

const grouping = ref<ContentItem[]>([])
const choosingGroup = ref(false)
function askGroup(items: ContentItem[]): void {
  grouping.value = items
  choosingGroup.value = true
}
const putInGroup = (name: string | null) =>
  content.change(instance.id, commands.groupContent(instance.id, paths(grouping.value), name))

async function load(): Promise<void> {
  try {
    await content.load(instance.id)
    failure.value = ''
  } catch (error) {
    failure.value = errorText(error)
  }
}
// The files can be changed from outside at any time.
const refresh = () => void (busy.value || load())
onMounted(() => {
  void load()
  addEventListener('focus', refresh)
})
onBeforeUnmount(() => removeEventListener('focus', refresh))
watch(busy, (now) => now || void load())

/** Chosen rows, as in a folder: a click chooses one, with Ctrl adds it and with Shift adds a range. */
const selected = ref<ReadonlySet<string>>(new Set())
const last = ref('')
const chosen = computed(() => shown.value.filter(({ path }) => selected.value.has(path)))
watch([kind, search, state, inGroup], () => (selected.value = new Set()))
function click(event: MouseEvent, item: ContentItem): void {
  const paths = shown.value.map(({ path }) => path)
  selected.value = pick(selected.value, paths, item.path, last.value, event.shiftKey, event.ctrlKey || event.metaKey)
  if (!event.shiftKey) last.value = item.path
}
const rows = useTemplateRef('rows')
const own = useId()
const rowId = (path: string) => `${own}-${encodeURIComponent(path)}`
/** The row where the keyboard is, for screen readers. */
const active = computed(() => (chosen.value.some(({ path }) => path === last.value) ? rowId(last.value) : undefined))
function keys(event: KeyboardEvent): void {
  if (event.target !== event.currentTarget) return
  const paths = shown.value.map(({ path }) => path)
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (step) {
    const next = Math.min(Math.max(paths.indexOf(last.value) + step, 0), paths.length - 1)
    last.value = paths[next] ?? ''
    selected.value = new Set([last.value])
    rows.value?.reveal(next)
  } else if (event.key === 'a' && (event.ctrlKey || event.metaKey)) selected.value = new Set(paths)
  else if (event.key === 'Escape') selected.value = new Set()
  else if (event.key === 'Delete' && chosen.value.length) void remove(chosen.value)
  else if (event.key === ' ' && chosen.value.length) void enable(chosen.value, !chosen.value[0]?.enabled)
  else return
  event.preventDefault()
}

const paths = (items: readonly ContentItem[]) => items.map(({ path }) => path)
async function enable(items: readonly ContentItem[], on: boolean): Promise<void> {
  // The switch answers at once. If it fails, the real state comes back.
  const change = items.filter((item) => item.enabled !== on)
  for (const item of change) item.enabled = on
  if (!(await content.change(instance.id, commands.enableContent(instance.id, paths(change), on)))) void load()
}
async function remove(items: readonly ContentItem[]): Promise<void> {
  const text =
    items.length === 1
      ? t('content.removed', { name: items[0]?.title ?? '' })
      : t('content.removed_count', { count: items.length })
  if (!(await content.change(instance.id, commands.removeContent(instance.id, paths(items))))) return
  selected.value = new Set()
  content.done(instance.id, text)
}

const query = computed(() => ({ instance: instance.id }))
const add = () => router.push({ name: 'discover', params: { kind: kind.value }, query: query.value })
const see = (item: ContentItem, tab: string) =>
  router.push({
    name: 'project',
    params: { source: sourceOf(item.project ?? ''), id: item.project ?? '' },
    query: { ...query.value, tab },
  })
const folder = () => commands.openPlace({ type: 'instance', id: instance.id }).catch(report)

function actions(item: ContentItem): MenuItem[] {
  const own: MenuItem[] = item.project
    ? [
        { label: t('content.page'), icon: ExternalLink, action: () => void see(item, 'about') },
        { label: t('content.other_version'), icon: ListRestart, action: () => void see(item, 'versions') },
        {
          label: t(item.locked ? 'content.unlock' : 'content.lock'),
          icon: item.locked ? LockOpen : Lock,
          action: () =>
            void content.change(instance.id, commands.lockContent(instance.id, item.path, !item.locked)),
        },
      ]
    : []
  return [
    ...own,
    { label: t(item.group ? 'group.change' : 'group.add'), icon: Layers, action: () => askGroup([item]) },
    {
      label: t('content.remove'),
      icon: Trash2,
      danger: true,
      separated: true,
      disabled: busy.value,
      action: () => void remove([item]),
    },
  ]
}

const undoable = computed(() => undoText(list.value?.last, t))

const check = () => commands.checkUpdates(instance.id)
const plan = (requests: ContentRequest[], world: string | null) => commands.planContent(instance.id, requests, world)
const install = (found: InstallPlan, world: string | null, text: string) =>
  content.install(instance.id, found, world, text)

/** Files dropped on the window. Data packs also need a world. */
const dropped = ref<string[]>([])
const asking = ref(false)
const worlds = ref<string[]>([])
const world = ref('')
async function bring(files: string[], where: string | null = null): Promise<void> {
  try {
    content.lists.set(instance.id, await commands.importContent(instance.id, files, where))
    content.done(instance.id, t('content.added', { count: files.length }))
  } catch (error) {
    if (errorCode(error) !== 'no_world') return report(error)
    worlds.value = await commands.worlds(instance.id).catch(() => [])
    if (!worlds.value.length) return report(error)
    world.value = worlds.value[0] ?? ''
    dropped.value = files
    asking.value = true
  }
}
function bringToWorld(): void {
  asking.value = false
  void bring(dropped.value, world.value)
}
/** A mod can do anything on the computer, and nobody checked a file that comes from outside. */
const trusting = ref(false)
function receive(files: string[]): void {
  if (!files.some((file) => /\.jar$/i.test(file))) return void bring(files)
  dropped.value = files
  trusting.value = true
}
async function browse(): Promise<void> {
  try {
    const files = await commands.choose('content')
    if (files.length) receive(files)
  } catch (error) {
    report(error)
  }
}
function trust(): void {
  trusting.value = false
  void bring(dropped.value)
}
const names = computed(() => dropped.value.map((file) => file.split(/[\\/]/).at(-1)).join(', '))
// Modpacks are for the whole window.
const over = useDrops((paths) => {
  const files = paths.filter((path) => !isPack(path))
  if (files.length) receive(files)
})
</script>

<template>
  <section class="relative flex min-h-0 flex-col gap-3" :aria-label="t('content.title')">
    <div class="flex flex-wrap items-center gap-2">
      <UiTabs v-model="kind" :options="kinds" :label="t('content.kind')" role="radiogroup" />
      <div class="ml-auto flex items-center gap-2">
        <UiButton icon :aria-label="undoable || t('content.undo')" :title="undoable" :disabled="!undoable || busy" @click="content.undo(instance.id)">
          <Undo2 />
        </UiButton>
        <UiButton :disabled="!list?.items.length || busy" @click="updating = true">
          <RefreshCw /> {{ t('content.updates') }}
        </UiButton>
        <UiButton icon :aria-label="t('content.from_files')" :title="t('content.from_files')" :disabled="busy" @click="browse">
          <FilePlus />
        </UiButton>
        <UiButton @click="add"><Plus /> {{ t('content.add') }}</UiButton>
      </div>
    </div>
    <div v-if="mine.length" class="flex flex-wrap items-center gap-2">
      <label class="field min-w-44 flex-1">
        <Search :size="16" />
        <input v-model="search" type="search" :placeholder="t('state.search')" :aria-label="t('state.search')">
      </label>
      <template v-if="chosen.length > 1">
        <span class="px-1 font-semibold text-strong">{{ t('content.selected', { count: chosen.length }) }}</span>
        <UiButton :disabled="busy" @click="enable(chosen, true)">{{ t('content.enable') }}</UiButton>
        <UiButton :disabled="busy" @click="enable(chosen, false)">{{ t('content.disable') }}</UiButton>
        <UiButton icon :aria-label="t('group.add')" :title="t('group.add')" @click="askGroup(chosen)"><Layers /></UiButton>
        <UiButton icon :aria-label="t('content.remove')" :title="t('content.remove')" :disabled="busy" @click="remove(chosen)">
          <Trash2 />
        </UiButton>
      </template>
      <template v-else>
        <UiSelect v-if="groups.length" v-model="inGroup" :options="groupOptions" :label="t('group.title')" />
        <UiSelect v-model="state" :options="states" :label="t('content.show')" />
        <UiSelect v-model="order" :options="orders" :label="t('library.order.label')" />
      </template>
    </div>

    <div class="files">
      <StateMessage v-if="failure" fill alert :icon="SearchX" :title="t('state.failed')" :text="failure">
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </StateMessage>
      <div v-else-if="!list" class="grid gap-2 p-3" aria-busy="true">
        <SkeletonBox v-for="i in 4" :key="i" class="h-11" />
      </div>
      <StateMessage
        v-else-if="!mine.length"
        fill
        :icon="PackageOpen"
        :title="t(`content.empty.${kind}`)"
        :text="t(kind === 'mod' && !instance.loader ? 'content.vanilla_help' : 'content.empty_help')"
      >
        <UiButton @click="folder"><FolderOpen /> {{ t('instance.folder') }}</UiButton>
      </StateMessage>
      <p v-else-if="!shown.length" class="p-4 text-soft">{{ t('library.nothing') }}</p>
      <VirtualList
        v-else
        ref="rows"
        v-slot="{ item, index }"
        :items="shown"
        :row="ROW"
        class="h-full"
        tabindex="0"
        role="grid"
        :aria-rowcount="shown.length"
        :aria-activedescendant="active"
        aria-multiselectable="true"
        :aria-label="t(`kind.${kind}`)"
        @keydown="keys"
      >
        <FileRow
          :id="rowId(item.path)"
          :key="item.path"
          :item
          :chosen="selected.has(item.path)"
          grid
          :aria-rowindex="index + 1"
          :aria-selected="selected.has(item.path)"
          @click="click($event, item)"
        >
          <span v-if="item.group && !inGroup" class="max-w-36 truncate rounded-pill bg-(--plain) px-2 py-0.5 text-xs font-semibold">{{ item.group }}</span>
          <span v-if="item.from_pack" :title="t('pack.from_pack')"><Package :size="15" class="text-soft" :aria-label="t('pack.from_pack')" /></span>
          <span v-if="item.locked" :title="t('content.locked')"><Lock :size="15" :aria-label="t('content.locked')" /></span>
          <span class="flex items-center gap-1.5" @click.stop>
            <ToggleSwitch
              :model-value="item.enabled"
              :label="t('content.enabled', { name: item.title })"
              :disabled="busy"
              @update:model-value="enable([item], $event)"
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

    <ContentGroupDialog v-model:open="choosingGroup" :groups :grouped="grouping.some((item) => item.group)" :save="putInGroup" />
    <UpdatesDialog v-model:open="updating" :game="instance.game" :check :plan :install />
    <UiModal v-model:open="trusting" :title="t('content.trust')">
      <p class="font-semibold text-strong wrap-anywhere">{{ names }}</p>
      <p class="mt-2">{{ t('content.trust_help') }}</p>
      <template #actions>
        <UiButton @click="trusting = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="primary" @click="trust">{{ t('content.add') }}</UiButton>
      </template>
    </UiModal>
    <UiModal v-model:open="asking" :title="t('content.which_world')">
      <UiSelect v-model="world" :options="worlds.map((value) => ({ value, label: value }))" :label="t('content.world')" />
      <template #actions>
        <UiButton @click="asking = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="primary" @click="bringToWorld">{{ t('content.add') }}</UiButton>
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
.files :deep([role='grid'] > div),
.files :deep([role='grid'] > div > div) {
  min-width: 0;
}
.files :deep([role='grid']:focus-visible) {
  outline-offset: -3px;
}
</style>
