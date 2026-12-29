<script setup lang="ts">
import { getCurrentWebview } from '@tauri-apps/api/webview'
import {
  Ellipsis,
  ExternalLink,
  FileDown,
  FilePlus,
  FolderOpen,
  ListRestart,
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
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorCode, errorText, report } from '../errors'
import { commands, type ContentItem, type InstanceView } from '../ipc/bindings'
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
import { isPack } from '../shell/openings'
import { arrange, ORDERS, pick } from './list'
import ProjectIcon from './ProjectIcon.vue'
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
const shown = computed(() => arrange(mine.value, search.value, state.value, order.value))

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
let last = ''
const chosen = computed(() => shown.value.filter(({ path }) => selected.value.has(path)))
watch([kind, search, state], () => (selected.value = new Set()))
function click(event: MouseEvent, item: ContentItem): void {
  const paths = shown.value.map(({ path }) => path)
  selected.value = pick(selected.value, paths, item.path, last, event.shiftKey, event.ctrlKey || event.metaKey)
  if (!event.shiftKey) last = item.path
}
const rows = useTemplateRef('rows')
function keys(event: KeyboardEvent): void {
  if (event.target !== event.currentTarget) return
  const paths = shown.value.map(({ path }) => path)
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (step) {
    const next = Math.min(Math.max(paths.indexOf(last) + step, 0), paths.length - 1)
    last = paths[next] ?? ''
    selected.value = new Set([last])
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
    {
      label: t('content.remove'),
      icon: Trash2,
      danger: true,
      separated: own.length > 0,
      disabled: busy.value,
      action: () => void remove([item]),
    },
  ]
}

const undoable = computed(() => {
  const change = list.value?.last
  if (!change) return ''
  const [first, ...rest] = change.titles
  const names = first ? (rest.length ? t('content.and_more', { name: first, count: rest.length }) : first) : ''
  return t(`content.change.${change.kind}`, { names })
})

/** Files dropped on the window. Data packs also need a world. */
const over = ref(false)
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
let stopDrops: (() => void) | undefined
let gone = false
onMounted(async () => {
  const stop = await getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === 'enter') over.value = payload.paths.length > 0
    else if (payload.type !== 'over') over.value = false
    if (payload.type !== 'drop') return
    // Modpacks are for the whole window.
    const files = payload.paths.filter((path) => !isPack(path))
    if (files.length) receive(files)
  })
  if (gone) stop()
  else stopDrops = stop
})
onBeforeUnmount(() => {
  gone = true
  stopDrops?.()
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
        <UiButton icon :aria-label="t('content.remove')" :title="t('content.remove')" :disabled="busy" @click="remove(chosen)">
          <Trash2 />
        </UiButton>
      </template>
      <template v-else>
        <UiSelect v-model="state" :options="states" :label="t('content.show')" />
        <UiSelect v-model="order" :options="orders" :label="t('library.order.label')" />
      </template>
    </div>

    <div class="files">
      <StateMessage v-if="failure" alert :icon="SearchX" :title="t('state.failed')" :text="failure">
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </StateMessage>
      <div v-else-if="!list" class="grid gap-2 p-3" aria-busy="true">
        <SkeletonBox v-for="i in 4" :key="i" class="h-11" />
      </div>
      <StateMessage
        v-else-if="!mine.length"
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
        v-slot="{ item }"
        :items="shown"
        :row="ROW"
        class="h-full"
        tabindex="0"
        role="listbox"
        aria-multiselectable="true"
        :aria-label="t(`kind.${kind}`)"
        @keydown="keys"
      >
        <div
          :key="item.path"
          class="file"
          :class="{ off: !item.enabled, on: selected.has(item.path) }"
          role="option"
          :aria-selected="selected.has(item.path)"
          @click="click($event, item)"
        >
          <ProjectIcon :url="item.icon_url" :size="38" class="fade" />
          <div class="fade min-w-0 flex-1">
            <p class="truncate font-semibold text-strong">{{ item.title }}</p>
            <p class="truncate text-xs text-soft">
              <template v-if="item.world">{{ item.world }} · </template>
              <template v-if="item.version">{{ item.version }} · </template>{{ item.file }}
            </p>
          </div>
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
        </div>
      </VirtualList>
    </div>
    <div v-if="over" class="drop"><FileDown :size="34" /> {{ t('content.drop') }}</div>

    <UpdatesDialog v-model:open="updating" :instance />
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
.files :deep([role='listbox'] > div),
.files :deep([role='listbox'] > div > div) {
  min-width: 0;
}
.files :deep([role='listbox']:focus-visible) {
  outline-offset: -3px;
}
.file {
  display: flex;
  height: 58px;
  align-items: center;
  gap: 12px;
  padding: 0 14px;
}
.file:hover {
  background: var(--plain);
}
.file.on {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
.file.off .fade {
  opacity: 0.5;
}
.drop {
  position: absolute;
  z-index: 5;
  inset: 0;
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 10px;
  border: 2px dashed var(--accent-text);
  border-radius: var(--r-card);
  background: color-mix(in srgb, var(--surface-1) 82%, transparent);
  color: var(--text-strong);
  font-size: 16px;
  font-weight: 700;
  pointer-events: none;
}
</style>
