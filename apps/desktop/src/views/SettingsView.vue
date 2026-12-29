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
  <div class="mx-auto grid max-w-5xl grid-cols-[190px_1fr] items-start gap-8 p-6">
    <nav class="sticky top-2 grid gap-1" :aria-label="t('nav.settings')">
      <RouterLink
        v-for="{ name, icon } in sections"
        :key="name"
        class="section"
        :class="{ on: name === current.name }"
        :aria-current="name === current.name ? 'page' : undefined"
        :to="{ name: 'settings', params: { section: name } }"
        replace
        draggable="false"
      >
        <component :is="icon" :size="18" /> {{ t(`settings.${name}`) }}
      </RouterLink>
    </nav>
    <TabPanel :index role="region" :aria-label="t(`settings.${current.name}`)" class="min-w-0 pb-10">
      <h1 class="mb-5 text-xl">{{ t(`settings.${current.name}`) }}</h1>
      <component :is="current.view" />
    </TabPanel>
  </div>
</template>

<style scoped>
.section {
  display: flex;
  height: 38px;
  align-items: center;
  gap: 10px;
  border-radius: var(--r-pill);
  padding: 0 14px;
  cursor: default;
  font-weight: 600;
  transition:
    background-color 0.15s,
    color 0.15s;
}
.section:hover {
  background: var(--plain);
  color: var(--text-strong);
}
.section.on {
  background: var(--plain-hover);
  color: var(--text-strong);
}
:global([data-design='basalt'] a.section) {
  border-radius: var(--r-button);
}
:global([data-design='basalt'] a.section.on) {
  background: var(--slab);
  color: var(--on-accent);
}
</style>
