<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { loaderNames } from '../instance/loaders'
import type { Choice } from '../instance/PickList.vue'
import VersionPicker from '../instance/VersionPicker.vue'
import { commands, type GameVersion } from '../ipc/bindings'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiChip from '../ui/UiChip.vue'
import { softwareNames } from '../servers/software'
import { categoryIcon } from './categoryIcons'
import { categories, loadCategories, useCategoryName } from './categories'
import { loadersOf, type Shelf } from './kinds'
import { filters } from './search'
import { source } from './sources'

/** With an instance or a server, its version and loader are used instead of asking for them. */
const { kind, preset } = defineProps<{ kind: Shelf; preset: boolean }>()
const { t } = useI18n()
const nameOf = useCategoryName()

const games = ref<GameVersion[]>([])
const everything = ref(false)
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
  if (source.value === 'modrinth') return loadersOf[kind]
  return filters.game && (kind === 'mod' || kind === 'modpack') ? loadersOf[kind] : []
})
const gameChoices = computed<Choice[]>(() =>
  games.value.filter((one) => everything.value || one.kind === 'release').map(({ id }) => ({ value: id })),
)
const names: Record<string, string> = { ...loaderNames, ...softwareNames, iris: 'Iris', optifine: 'OptiFine' }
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
function toggle(list: 'loaders' | 'categories', name: string, on: boolean): void {
  set({ [list]: on ? [...filters[list], name] : filters[list].filter((one) => one !== name) })
}
</script>

<template>
  <div class="grid gap-5">
    <section v-if="!preset" class="grid gap-2">
      <VersionPicker
        :model-value="filters.game"
        :choices="gameChoices"
        :label="t('discover.version')"
        :empty="t('discover.any')"
        @update:model-value="set({ game: $event })"
      >
        <div class="mt-3 flex items-center justify-between gap-2">
          <label class="flex items-center gap-2.5">
            <ToggleSwitch v-model="everything" label="Snapshots" /> Snapshots
          </label>
          <UiButton :disabled="!filters.game" @click="set({ game: '' })">{{ t('discover.any') }}</UiButton>
        </div>
      </VersionPicker>
    </section>
    <section v-if="loaders.length && !(preset && (kind === 'mod' || kind === 'plugin'))">
      <h2 class="mb-2 text-xs text-soft">{{ t(kind === 'plugin' ? 'plugins.software' : 'create.loader') }}</h2>
      <div class="flex flex-wrap gap-1.5">
        <UiChip
          v-for="loader in loaders"
          :key="loader"
          :model-value="filters.loaders.includes(loader)"
          @update:model-value="toggle('loaders', loader, $event)"
        >
          {{ names[loader] }}
        </UiChip>
      </div>
    </section>
    <section v-if="source === 'modrinth'" class="grid gap-2.5">
      <label v-if="kind === 'mod'" class="flex items-center justify-between gap-3">
        {{ t('discover.client_only') }}
        <ToggleSwitch
          :model-value="filters.clientOnly"
          :label="t('discover.client_only')"
          @update:model-value="set({ clientOnly: $event })"
        />
      </label>
      <label class="flex items-center justify-between gap-3">
        {{ t('discover.open_source') }}
        <ToggleSwitch
          :model-value="filters.openSource"
          :label="t('discover.open_source')"
          @update:model-value="set({ openSource: $event })"
        />
      </label>
    </section>
    <section v-for="group in groups" :key="group.name">
      <h2 class="mb-2 text-xs text-soft">{{ nameOf(group.name) }}</h2>
      <div class="flex flex-wrap gap-1.5">
        <UiChip
          v-for="name in group.items"
          :key="name"
          :model-value="filters.categories.includes(name)"
          @update:model-value="toggle('categories', name, $event)"
        >
          <span class="flex items-center gap-1.5">
            <component :is="categoryIcon(name)" :size="14" aria-hidden="true" /> {{ nameOf(name) }}
          </span>
        </UiChip>
      </div>
    </section>
  </div>
</template>
