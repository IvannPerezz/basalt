<script setup lang="ts">
import { AppWindow, Coffee, Flame, Gauge, Info, Languages, Paintbrush, RefreshCw, SlidersHorizontal, Terminal, UsersRound, Wrench } from '@lucide/vue'
import { computed, nextTick, useTemplateRef, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'

import { appearance } from '../appearance'
import { dialogs, type SettingsSection } from '../shell/dialogs'
import SideTabs from '../ui/SideTabs.vue'
import TabPanel from '../ui/TabPanel.vue'
import UiModal from '../ui/UiModal.vue'
import WindowControls from '../ui/WindowControls.vue'
import { isMac, useAppWindow } from '../window'
import AboutSettings from './AboutSettings.vue'
import AccountSettings from './AccountSettings.vue'
import AppearanceSettings from './AppearanceSettings.vue'
import BehaviorSettings from './BehaviorSettings.vue'
import CurseForgeSettings from './CurseForgeSettings.vue'
import GameSettings from './GameSettings.vue'
import LanguageSettings from './LanguageSettings.vue'
import ResourceSettings from './ResourceSettings.vue'
import SyncSettings from './SyncSettings.vue'
import TroubleSettings from './TroubleSettings.vue'

/** The settings of the app, over whatever was on the screen. */
const { t } = useI18n()
const route = useRoute()
const { focused, maximized, fullscreen, minimize, toggleMaximize, close } = useAppWindow()

const sections: { name: SettingsSection; group: 'app' | 'accounts' | 'instances' | 'system'; icon: Component; view: Component }[] = [
  { name: 'appearance', group: 'app', icon: Paintbrush, view: AppearanceSettings },
  { name: 'behavior', group: 'app', icon: SlidersHorizontal, view: BehaviorSettings },
  { name: 'language', group: 'app', icon: Languages, view: LanguageSettings },
  { name: 'accounts', group: 'accounts', icon: UsersRound, view: AccountSettings },
  { name: 'curseforge', group: 'accounts', icon: Flame, view: CurseForgeSettings },
  { name: 'java', group: 'instances', icon: Coffee, view: GameSettings },
  { name: 'window', group: 'instances', icon: AppWindow, view: GameSettings },
  { name: 'hooks', group: 'instances', icon: Terminal, view: GameSettings },
  { name: 'sync', group: 'instances', icon: RefreshCw, view: SyncSettings },
  { name: 'resources', group: 'system', icon: Gauge, view: ResourceSettings },
  { name: 'trouble', group: 'system', icon: Wrench, view: TroubleSettings },
  { name: 'about', group: 'system', icon: Info, view: AboutSettings },
]
const tabs = computed(() =>
  sections.map(({ name, group, icon }) => ({
    value: name,
    label: t(`settings.${name}`),
    icon,
    group: t(`settings.group.${group}`),
  })),
)
const index = computed(() => sections.findIndex(({ name }) => name === dialogs.settings.section))
const current = computed(() => sections[index.value])
/** The same page shows the three parts of how the game runs. */
const part = computed(() => (current.value?.view === GameSettings ? { part: current.value.name } : {}))

// Each section starts at its top.
const page = useTemplateRef('page')
watch(index, () => void nextTick(() => page.value?.scrollTo(0, 0)))
// Something here opened another page.
watch(
  () => route.fullPath,
  () => (dialogs.settings.open = false),
)
</script>

<template>
  <UiModal v-model:open="dialogs.settings.open" huge blur :title="t('nav.settings')" :origin="dialogs.settings.origin">
    <div class="grid min-h-0 flex-1 grid-cols-[222px_minmax(0,1fr)] gap-4">
      <SideTabs v-model="dialogs.settings.section" :options="tabs" :label="t('nav.settings')" class="sections" />
      <div ref="page" class="page">
        <TabPanel v-if="current" :index vertical :aria-label="t(`settings.${current.name}`)">
          <h3 class="mb-5 text-xl">{{ t(`settings.${current.name}`) }}</h3>
          <component :is="current.view" v-bind="part" />
        </TabPanel>
      </div>
    </div>
    <!-- The ones of the page are behind, blurred. -->
    <template v-if="!isMac && !fullscreen" #over>
      <div class="controls" data-tauri-drag-region>
        <WindowControls
          :look="appearance.windowButtons"
          :focused
          :maximized
          @minimize="minimize"
          @toggle-maximize="toggleMaximize"
          @close="close"
        />
      </div>
    </template>
  </UiModal>
</template>

<style scoped>
.sections {
  min-height: 0;
  overflow: hidden auto;
  gap: 2px;
  margin-bottom: -4px;
  padding: 0 12px 4px 0;
}
.sections :deep(.side-tab) {
  height: 35px;
}
/* What moves is clipped at the sides, but not the outline of what has the focus. */
.page {
  min-height: 0;
  overflow: hidden auto;
  margin: 0 -12px -4px -4px;
  padding: 2px 16px 16px 4px;
}
.controls {
  position: fixed;
  inset: 0 0 auto;
  display: flex;
  height: 44px;
  align-items: center;
  justify-content: flex-end;
}
</style>
