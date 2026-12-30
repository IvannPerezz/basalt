<script lang="ts">
import { ref, shallowRef } from 'vue'

import type { SearchPage } from '../ipc/bindings'

/** The last results stay, so going back from a project shows them at once. */
const page = shallowRef<SearchPage>()
const shownKey = ref('')
</script>

<script setup lang="ts">
import { ChevronLeft, ChevronRight, LayoutGrid, ListFilter, Rows3, Search, SearchX, TriangleAlert, WifiOff } from '@lucide/vue'
import { computed, onBeforeUnmount, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'

import DiscoverFilters from '../content/DiscoverFilters.vue'
import HitCard from '../content/HitCard.vue'
import { isShelf, SHELVES, type Shelf } from '../content/kinds'
import { filters, PAGE, SORTS, toQuery } from '../content/search'
import { hasCurseForge, source, SOURCES } from '../content/sources'
import { errorCode, errorText } from '../errors'
import { describe } from '../instance/loaders'
import { commands, type Hit } from '../ipc/bindings'
import { remembered } from '../remembered'
import { describeServer } from '../servers/software'
import { openInstall, openPack, openPlugin } from '../shell/dialogs'
import { useContent } from '../stores/content'
import { useInstances } from '../stores/instances'
import { useServers } from '../stores/servers'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiPopover from '../ui/UiPopover.vue'
import UiSelect from '../ui/UiSelect.vue'
import UiTabs from '../ui/UiTabs.vue'

const props = defineProps<{ kind?: string }>()
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const instances = useInstances()
const content = useContent()
const servers = useServers()

const kind = computed<Shelf>(() => (isShelf(props.kind) ? props.kind : 'mod'))
const kinds = computed(() => SHELVES.map((value) => ({ value, label: t(`kind.${value}`) })))
/** Each modpack has its own instance. */
const instance = computed(() =>
  kind.value === 'modpack' || kind.value === 'plugin' ? undefined : instances.byId(String(route.query.instance ?? '')),
)
const server = computed(() =>
  kind.value === 'plugin' ? servers.byId(String(route.query.server ?? '')) : undefined,
)
watch(kind, (now) => now === 'plugin' && !servers.loaded && void servers.load(), { immediate: true })
const layout = remembered('discover-layout', ['rows', 'tiles'])
const layouts = computed(() => [
  { value: 'rows' as const, label: t('library.layout.rows'), icon: Rows3 },
  { value: 'tiles' as const, label: t('library.layout.tiles'), icon: LayoutGrid },
])
const sorts = computed(() => SORTS.map((value) => ({ value, label: t(`discover.sort.${value}`) })))
const targets = computed(() =>
  kind.value === 'plugin'
    ? [
        { value: '', label: t('plugins.any') },
        ...servers.list.map((one) => ({ value: one.id, label: `${one.name} · ${describeServer(one)}` })),
      ]
    : [
  { value: '', label: t('discover.any_instance') },
  ...instances.recent.map((one) => ({ value: one.id, label: `${one.name} · ${describe(one)}` })),
      ],
)
const names = { modrinth: 'Modrinth', curseforge: 'CurseForge' }
const sources = computed(() =>
  SOURCES.map((value) => ({ value, label: value === 'both' ? t('discover.both') : names[value] })),
)
/** Categories have other names in each source. */
function from(value: (typeof SOURCES)[number]): void {
  // CurseForge takes fewer versions.
  Object.assign(filters, { page: 0, categories: [], games: filters.games.slice(-4) })
  source.value = value
}

function show(value: Shelf): void {
  Object.assign(filters, { page: 0, categories: [], loaders: [] })
  void router.replace({ name: 'discover', params: { kind: value }, query: route.query })
}
/** Plugins go in a server, and the rest in an instance. */
const about = (id: string | undefined) => (id ? { [kind.value === 'plugin' ? 'server' : 'instance']: id } : {})
function target(id: string): void {
  filters.page = 0
  void router.replace({ name: 'discover', params: { kind: kind.value }, query: about(id) })
}

/** Without a loader there are no mods to look for. */
const vanilla = computed(() => kind.value === 'mod' && Boolean(instance.value && !instance.value.loader))
const query = computed(() => toQuery(kind.value, filters, instance.value, source.value, server.value))
const preset = computed(() => Boolean(instance.value ?? server.value))
const active = computed(
  () =>
    query.value.categories.length +
    (server.value || (instance.value && kind.value === 'mod') ? 0 : query.value.loaders.length) +
    Number(query.value.client_only) +
    Number(query.value.open_source) +
    (preset.value ? 0 : filters.games.length),
)
const key = computed(() => JSON.stringify([source.value, query.value]))
const failure = ref<unknown>()
const loading = ref(false)
let timer: ReturnType<typeof setTimeout> | undefined

async function search(): Promise<void> {
  const mine = key.value
  loading.value = true
  failure.value = undefined
  try {
    const answer = await commands.searchContent(source.value === 'both' ? null : source.value, query.value)
    if (mine !== key.value) return
    page.value = answer
    shownKey.value = mine
  } catch (error) {
    if (mine === key.value && errorCode(error) !== 'cancelled') failure.value = error
  }
  if (mine === key.value) loading.value = false
}
watch(
  key,
  () => {
    clearTimeout(timer)
    if (vanilla.value || key.value === shownKey.value) {
      loading.value = false
      return
    }
    loading.value = true
    // Not one request for each letter.
    timer = setTimeout(() => void search(), 220)
  },
  { immediate: true },
)
watch(kind, () => (page.value = undefined))
onBeforeUnmount(() => clearTimeout(timer))

watch(
  () => instance.value?.id,
  (id) => {
    if (id && !content.lists.has(id)) content.load(id).catch(console.warn)
  },
  { immediate: true },
)

watch(
  () => server.value?.id,
  (id) => {
    if (id && !servers.plugins.has(id)) servers.read(id).catch(console.warn)
  },
  { immediate: true },
)
const installed = (hit: Hit) =>
  Boolean(
    (instance.value && content.installed(instance.value.id, hit.id)) ||
      (server.value && servers.installed(server.value.id, hit.id)),
  )

const pages = computed(() => Math.max(1, Math.ceil((page.value?.total ?? 0) / PAGE)))
function turn(step: number): void {
  filters.page += step
  document.querySelector('main')?.scrollTo({ top: 0 })
}
const place = ({ id, source }: Hit) => ({
  name: 'project',
  params: { source, id },
  query: about((instance.value ?? server.value)?.id),
})
function install({ id, title, icon_url = null }: Hit): void {
  const project = { id, title, icon_url }
  if (kind.value === 'modpack') openPack({ project })
  else if (kind.value === 'plugin') openPlugin({ project, server: server.value?.id })
  else openInstall({ project, kinds: [kind.value], instance: instance.value?.id })
}
/** With a large zoom there is no room for a column, so the filters are behind a button. */
const room = matchMedia('(width >= 860px)')
const wide = ref(room.matches)
const measure = () => (wide.value = room.matches)
room.addEventListener('change', measure)
onBeforeUnmount(() => room.removeEventListener('change', measure))

function clear(): void {
  Object.assign(filters, {
    text: '',
    page: 0,
    games: [],
    loaders: [],
    categories: [],
    clientOnly: false,
    openSource: false,
  })
}
</script>

<template>
  <div class="mx-auto grid max-w-7xl content-start gap-4 p-6">
    <h1 class="sr-only">{{ t('nav.discover') }}</h1>
    <header class="flex flex-wrap items-center justify-between gap-3">
      <UiTabs :model-value="kind" :options="kinds" :label="t('content.kind')" @update:model-value="show" />
      <UiSelect
        v-if="kind !== 'modpack'"
        :model-value="(instance ?? server)?.id ?? ''"
        :options="targets"
        :label="t('discover.for')"
        :prefix="`${t('discover.for')}: `"
        @update:model-value="target"
      />
    </header>
    <div class="flex flex-wrap items-center gap-3">
      <label class="field min-w-56 flex-1">
        <Search :size="17" />
        <input
          v-model="filters.text"
          type="search"
          autofocus
          :placeholder="t(`discover.search.${kind}`)"
          :aria-label="t(`discover.search.${kind}`)"
          @input="filters.page = 0"
        >
      </label>
      <UiPopover v-if="!wide" :label="t('discover.filters')">
        <template #default="{ toggle, attrs }">
          <UiButton v-bind="attrs" @click="toggle">
            <ListFilter /> {{ t('discover.filters') }}<template v-if="active"> · {{ active }}</template>
          </UiButton>
        </template>
        <template #panel><DiscoverFilters :kind :preset :active @clear="clear" /></template>
      </UiPopover>
      <UiTabs
        v-if="hasCurseForge"
        :model-value="source"
        :options="sources"
        :label="t('discover.source')"
        role="radiogroup"
        @update:model-value="from"
      />
      <UiSelect
        :model-value="filters.sort"
        :options="sorts"
        :label="t('library.order.label')"
        @update:model-value="Object.assign(filters, { sort: $event, page: 0 })"
      />
      <UiTabs v-model="layout" :options="layouts" :label="t('library.layout.label')" role="radiogroup" />
    </div>

    <div class="columns" :class="{ wide }">
      <div class="grid min-w-0 content-start gap-4">
        <StateMessage v-if="vanilla" :icon="SearchX" :title="t('discover.vanilla')" :text="t('discover.vanilla_help')" />
        <StateMessage v-else-if="failure" alert :icon="WifiOff" :title="t('state.failed')" :text="errorText(failure)">
          <UiButton @click="search">{{ t('state.retry') }}</UiButton>
        </StateMessage>
        <div v-else-if="!page" class="grid gap-3" aria-busy="true">
          <SkeletonBox v-for="i in 6" :key="i" class="h-24" />
        </div>
        <StateMessage
          v-else-if="!page.hits.length"
          :icon="SearchX"
          :title="t('library.nothing')"
          :text="t('library.nothing_help')"
        >
          <UiButton @click="clear">{{ t('discover.clear') }}</UiButton>
        </StateMessage>
        <template v-else>
          <p v-if="page.failed" role="alert" class="flex items-center gap-3 text-(--warn-text)">
            <TriangleAlert :size="16" class="flex-none" /> {{ t('discover.one_failed', { name: names[page.failed] }) }}
            <UiButton @click="search">{{ t('state.retry') }}</UiButton>
          </p>
          <div class="results" :class="[layout, { stale: loading }]" :aria-busy="loading">
            <HitCard
              v-for="hit in page.hits"
              :key="hit.id"
              :hit
              :layout
              :from="source === 'both' ? names[hit.source] : undefined"
              :to="place(hit)"
              :installed="installed(hit)"
              @install="install(hit)"
            />
          </div>
          <nav v-if="pages > 1" class="flex items-center justify-center gap-3" :aria-label="t('discover.pages')">
            <UiButton icon :aria-label="t('discover.previous')" :disabled="filters.page === 0" @click="turn(-1)">
              <ChevronLeft />
            </UiButton>
            <span class="tabular-nums">{{ t('discover.page', { page: filters.page + 1, pages }) }}</span>
            <UiButton icon :aria-label="t('discover.next')" :disabled="filters.page + 1 >= pages" @click="turn(1)">
              <ChevronRight />
            </UiButton>
          </nav>
        </template>
      </div>
      <aside v-if="wide" class="filters" :aria-label="t('discover.filters')">
        <DiscoverFilters :kind :preset :active @clear="clear" />
      </aside>
    </div>
  </div>
</template>

<style scoped>
.columns.wide {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 240px;
  gap: 16px;
}
/* It stays while the results move, and moves on its own if it is longer than the window. A second bar
   next to the one of the page would be confusing. */
.filters {
  position: sticky;
  top: 8px;
  align-self: start;
  max-height: calc(100vh - 68px);
  scrollbar-width: none;
  overflow-y: auto;
  border-radius: var(--r-card);
}
.filters::-webkit-scrollbar {
  display: none;
}
.results {
  display: grid;
  gap: 10px;
  transition: opacity 0.15s;
}
.results.tiles {
  grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
}
.results.stale {
  opacity: 0.55;
}
</style>
