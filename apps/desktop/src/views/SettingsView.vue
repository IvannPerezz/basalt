<script setup lang="ts">
import { Coffee, Flame, HardDrive, Info, Languages, Paintbrush, SlidersHorizontal, UsersRound } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import AboutSettings from '../settings/AboutSettings.vue'
import AccountSettings from '../settings/AccountSettings.vue'
import AppearanceSettings from '../settings/AppearanceSettings.vue'
import CurseForgeSettings from '../settings/CurseForgeSettings.vue'
import DefaultSettings from '../settings/DefaultSettings.vue'
import JavaSettings from '../settings/JavaSettings.vue'
import LanguageSettings from '../settings/LanguageSettings.vue'
import StorageSettings from '../settings/StorageSettings.vue'
import SlideMark from '../ui/SlideMark.vue'
import TabPanel from '../ui/TabPanel.vue'

const { section = 'appearance' } = defineProps<{ section?: string }>()
const { t } = useI18n()

const sections = [
  { name: 'appearance', icon: Paintbrush, view: AppearanceSettings },
  { name: 'language', icon: Languages, view: LanguageSettings },
  { name: 'accounts', icon: UsersRound, view: AccountSettings },
  { name: 'defaults', icon: SlidersHorizontal, view: DefaultSettings },
  { name: 'java', icon: Coffee, view: JavaSettings },
  { name: 'storage', icon: HardDrive, view: StorageSettings },
  { name: 'curseforge', icon: Flame, view: CurseForgeSettings },
  { name: 'about', icon: Info, view: AboutSettings },
] as const

const index = computed(() =>
  Math.max(
    0,
    sections.findIndex(({ name }) => name === section),
  ),
)
const current = computed(() => sections[index.value] ?? sections[0])
</script>

<template>
  <!-- What moves is clipped, or it would show the scrollbar for a moment. -->
  <div class="mx-auto grid min-h-full max-w-5xl grid-cols-[190px_1fr] items-start gap-8 overflow-y-clip p-6">
    <nav class="sticky top-6 grid gap-1" :aria-label="t('nav.settings')">
      <SlideMark />
      <RouterLink
        v-for="{ name, icon } in sections"
        :key="name"
        class="side-tab"
        :class="{ on: name === current.name }"
        :aria-current="name === current.name ? 'page' : undefined"
        :to="{ name: 'settings', params: { section: name } }"
        replace
        draggable="false"
      >
        <component :is="icon" :size="18" /> {{ t(`settings.${name}`) }}
      </RouterLink>
    </nav>
    <TabPanel :index vertical role="region" :aria-label="t(`settings.${current.name}`)" class="min-w-0 pb-10">
      <h1 class="mb-5 text-xl">{{ t(`settings.${current.name}`) }}</h1>
      <component :is="current.view" />
    </TabPanel>
  </div>
</template>
