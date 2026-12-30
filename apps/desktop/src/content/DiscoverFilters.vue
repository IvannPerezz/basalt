<script setup lang="ts">
import { Code, Monitor, Search, X } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { commands, type GameVersion } from '../ipc/bindings'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import { categoryIcon } from './categoryIcons'
import { categories, loadCategories, useCategoryName } from './categories'
import FilterGroup from './FilterGroup.vue'
import FilterRow from './FilterRow.vue'
import { loadersOf, type Shelf } from './kinds'
import { platformsOf } from './platforms'
import { filters } from './search'
import { source } from './sources'

/** With an instance or a server, its version and loader are used instead of asking for them. */
const { kind, preset } = defineProps<{ kind: Shelf; preset: boolean; /** How many are on. */ active: number }>()
const emit = defineEmits<{ clear: [] }>()
const { t } = useI18n()
const nameOf = useCategoryName()

const games = ref<GameVersion[]>([])
const everything = ref(false)
const wanted = ref('')
onMounted(async () => {
  try {
    games.value = await commands.gameVersions()
  } catch (error) {
    console.warn(error)
  }
})
/** Each source has its own, so there are none for both. */
const mine = computed(() => (source.value === 'both' ? [] : categories[source.value]))
watch(source, (now) => void (now !== 'both' && loadCategories(now)), { immediate: true })
/** CurseForge only looks for a loader together with a version. */
const loaders = computed(() => {
  const usable = source.value === 'modrinth' || (filters.games.length && (kind === 'mod' || kind === 'modpack'))
  return usable ? loadersOf[kind].flatMap((loader) => platformsOf([loader]).map((one) => ({ ...one, loader }))) : []
})
/** The chosen ones are always there, or it would not be possible to remove them. */
const gameChoices = computed(() =>
  games.value
    .filter(
      ({ id, kind: type }) =>
        filters.games.includes(id) || ((everything.value || type === 'release') && id.includes(wanted.value.trim())),
    )
    .map(({ id }) => id),
)
const groups = computed(() => {
  const all = mine.value.filter((one) => one.kind === kind)
  return [...new Set(all.map((one) => one.group))].map((group) => ({
    name: group,
    items: all.filter((one) => one.group === group).map((one) => one.name),
  }))
})

/** Any change goes back to the first page. */
function set(change: Partial<typeof filters>): void {
  Object.assign(filters, change, { page: 0 })
}
/** The most versions that CurseForge takes in one search. */
const MOST = 4
function toggle(list: 'games' | 'loaders' | 'categories', name: string, on: boolean): void {
  const next = on ? [...filters[list], name] : filters[list].filter((one) => one !== name)
  set({ [list]: list === 'games' && source.value !== 'modrinth' ? next.slice(-MOST) : next })
}
</script>

<template>
  <div class="grid grid-cols-1 content-start gap-2.5">
    <UiButton v-if="active" class="w-full" @click="emit('clear')"><X /> {{ t('discover.clear') }} · {{ active }}</UiButton>
    <FilterGroup v-if="!preset" name="games" :title="t('discover.version')" :count="filters.games.length">
      <label class="field mb-1.5 h-8!">
        <Search :size="15" />
        <input v-model="wanted" type="search" :placeholder="t('state.search')" :aria-label="t('state.search')">
      </label>
      <div class="list">
        <FilterRow
          v-for="game in gameChoices"
          :key="game"
          :label="game"
          :model-value="filters.games.includes(game)"
          @update:model-value="toggle('games', game, $event)"
        />
        <p v-if="games.length && !gameChoices.length" class="px-3 py-2 text-soft">{{ t('library.nothing') }}</p>
      </div>
      <label class="mt-2 flex items-center justify-between gap-2.5 px-3">
        Snapshots <ToggleSwitch v-model="everything" label="Snapshots" />
      </label>
    </FilterGroup>
    <FilterGroup
      v-if="loaders.length && !(preset && (kind === 'mod' || kind === 'plugin'))"
      name="loaders"
      :title="t(kind === 'plugin' ? 'plugins.software' : 'create.loader')"
      :count="filters.loaders.length"
    >
      <FilterRow
        v-for="{ loader, name, icon } in loaders"
        :key="loader"
        :label="name"
        :icon
        :model-value="filters.loaders.includes(loader)"
        @update:model-value="toggle('loaders', loader, $event)"
      />
    </FilterGroup>
    <FilterGroup
      v-for="group in groups"
      :key="group.name"
      :name="group.name"
      :title="nameOf(group.name)"
      :count="group.items.filter((name) => filters.categories.includes(name)).length"
    >
      <FilterRow
        v-for="name in group.items"
        :key="name"
        :label="nameOf(name)"
        :icon="categoryIcon(name)"
        :model-value="filters.categories.includes(name)"
        @update:model-value="toggle('categories', name, $event)"
      />
    </FilterGroup>
    <FilterGroup
      v-if="source === 'modrinth'"
      name="more"
      :title="t('discover.more')"
      :count="Number(filters.clientOnly && kind === 'mod') + Number(filters.openSource)"
    >
      <FilterRow
        v-if="kind === 'mod'"
        :label="t('discover.client_only')"
        :icon="Monitor"
        :model-value="filters.clientOnly"
        @update:model-value="set({ clientOnly: $event })"
      />
      <FilterRow
        :label="t('discover.open_source')"
        :icon="Code"
        :model-value="filters.openSource"
        @update:model-value="set({ openSource: $event })"
      />
    </FilterGroup>
  </div>
</template>

<style scoped>
.list {
  max-height: 212px;
  overflow-y: auto;
}
</style>
