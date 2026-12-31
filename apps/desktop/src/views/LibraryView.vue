<script setup lang="ts">
import { Box, Columns2, LayoutGrid, Plus, Rows3, Search, SearchX } from '@lucide/vue'
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import InstanceCard from '../instance/InstanceCard.vue'
import { loaderNames, type LoaderChoice } from '../instance/loaders'
import { FlipGroup } from '../motion'
import { remembered } from '../remembered'
import { openCreate } from '../shell/dialogs'
import LoadGate from '../shell/LoadGate.vue'
import { useInstances } from '../stores/instances'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiChip from '../ui/UiChip.vue'
import UiSelect from '../ui/UiSelect.vue'
import UiTabs from '../ui/UiTabs.vue'
import { arrange, layouts, parseSizes, percents } from './library'

const { t } = useI18n()
const instances = useInstances()

const orders = ['recent', 'name', 'created', 'played'] as const
const order = remembered('library-order', orders)
const orderOptions = computed(() => orders.map((value) => ({ value, label: t(`library.order.${value}`) })))

const layout = remembered('library-layout', layouts)
const layoutIcons = { columns: Columns2, rows: Rows3, tiles: LayoutGrid }
const layoutOptions = computed(() =>
  layouts.map((value) => ({ value, label: t(`library.layout.${value}`), icon: layoutIcons[value] })),
)
/** Each layout has its own size. */
const SIZES = 'library-sizes'
const sizes = reactive(parseSizes(localStorage.getItem(SIZES)))
watch(sizes, () => localStorage.setItem(SIZES, JSON.stringify(sizes)))
const size = computed(() => sizes[layout.value] / 100)
const percent = computed({
  get: () => String(sizes[layout.value]),
  set: (value) => (sizes[layout.value] = Number(value)),
})
const percentOptions = percents.map((value) => ({ value: String(value), label: `${value} %` }))

/** The buttons of a card keep their size, so its width has a fixed part. */
const widths = { columns: [180, 120], tiles: [0, 168] } as const
const grid = computed(() => {
  if (layout.value === 'rows') return { gap: '6px' }
  const [fixed, variable] = widths[layout.value]
  const width = Math.round(fixed + variable * size.value)
  return { gap: '12px', gridTemplateColumns: `repeat(auto-fill, minmax(min(${width}px, 100%), 1fr))` }
})

const search = ref('')
const loaders = ref<LoaderChoice[]>([])
/** Only the loaders that are in use. */
const present = computed(() => {
  const used = new Set(instances.list.map(({ loader }) => loader?.kind ?? 'vanilla'))
  return (Object.keys(loaderNames) as LoaderChoice[]).filter((loader) => used.has(loader))
})
function filter(loader: LoaderChoice, on: boolean): void {
  loaders.value = on ? [...loaders.value, loader] : loaders.value.filter((l) => l !== loader)
}

const shelves = computed(() =>
  arrange(instances.list, {
    search: search.value,
    order: order.value,
    loaders: loaders.value.filter((loader) => present.value.includes(loader)),
  }),
)
</script>

<template>
  <div class="mx-auto flex min-h-full max-w-6xl flex-col gap-5 p-6">
    <header class="flex items-center justify-between gap-4">
      <h1 class="text-xl">{{ t('nav.library') }}</h1>
      <UiButton variant="primary" @click="openCreate"><Plus /> {{ t('create.title') }}</UiButton>
    </header>
    <LoadGate>
      <StateMessage
        v-if="!instances.list.length"
        class="flex-1 content-center"
        :icon="Box"
        :title="t('library.empty')"
        :text="t('library.empty_help')"
      />
      <template v-else>
        <div class="flex flex-wrap items-center gap-3">
          <label class="field min-w-56 flex-1">
            <Search :size="17" />
            <input v-model="search" type="search" :placeholder="t('library.search')" :aria-label="t('library.search')">
          </label>
          <UiSelect v-model="order" :options="orderOptions" :label="t('library.order.label')" />
          <UiTabs v-model="layout" :options="layoutOptions" :label="t('library.layout.label')" role="radiogroup" />
          <UiSelect v-model="percent" :options="percentOptions" :label="t('library.size')" />
        </div>
        <FlipGroup v-if="present.length > 1" class="flex flex-wrap gap-2">
          <UiChip
            v-for="loader in present"
            :key="loader"
            :model-value="loaders.includes(loader)"
            @update:model-value="filter(loader, $event)"
          >
            {{ loaderNames[loader] }}
          </UiChip>
        </FlipGroup>

        <StateMessage
          v-if="!shelves.length"
          class="flex-1 content-center"
          :icon="SearchX"
          :title="t('library.nothing')"
          :text="t('library.nothing_help')"
        />
        <section v-for="shelf in shelves" :key="shelf.name">
          <h2 v-if="shelf.name || shelves.length > 1" class="mb-2 text-base">
            {{ shelf.name || t('library.no_group') }}
            <span class="ml-1 text-soft tabular-nums">{{ shelf.items.length }}</span>
          </h2>
          <FlipGroup class="grid" :style="grid">
            <InstanceCard v-for="instance in shelf.items" :key="instance.id" :instance :layout :size />
          </FlipGroup>
        </section>
      </template>
    </LoadGate>
  </div>
</template>
