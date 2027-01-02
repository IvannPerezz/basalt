<script setup lang="ts">
import { ArrowLeft, CircleHelp, Ellipsis, Settings } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import ContentPanel from '../content/ContentPanel.vue'
import PackCard from '../content/PackCard.vue'
import CrashCard from '../instance/CrashCard.vue'
import FilesPanel from '../instance/FilesPanel.vue'
import InstanceIcon from '../instance/InstanceIcon.vue'
import InstanceMenu from '../instance/InstanceMenu.vue'
import InstancePlay from '../instance/InstancePlay.vue'
import { loaderNames } from '../instance/loaders'
import LogsPanel from '../instance/LogsPanel.vue'
import { wanted } from '../instance/logs'
import ScreenshotsPanel from '../instance/ScreenshotsPanel.vue'
import ServersPanel from '../instance/ServersPanel.vue'
import WorldsPanel from '../instance/WorldsPanel.vue'
import { openOptions } from '../shell/dialogs'
import LoadGate from '../shell/LoadGate.vue'
import { useApp } from '../stores/app'
import { useInstances } from '../stores/instances'
import StateMessage from '../ui/StateMessage.vue'
import TabPanel from '../ui/TabPanel.vue'
import UiButton from '../ui/UiButton.vue'
import UiTabs from '../ui/UiTabs.vue'

const { id } = defineProps<{ id: string }>()
const { t } = useI18n()
const { ago, duration } = useFormat()
const instances = useInstances()
const app = useApp()
const instance = computed(() => instances.byId(id))

const TABS = ['content', 'files', 'worlds', 'servers', 'screenshots', 'logs'] as const
const tab = ref<(typeof TABS)[number]>('content')
const tabs = computed(() => TABS.map((value) => ({ value, label: t(`${value}.title`) })))
// Someone wants to read the report of a crash.
watch(wanted, (file) => file && (tab.value = 'logs'), { immediate: true })

const facts = computed(() => {
  const it = instance.value
  if (!it) return []
  return [
    it.game,
    it.loader ? `${loaderNames[it.loader.kind]} ${it.loader.version}` : loaderNames.vanilla,
    ...(app.settings?.playtime !== false && it.played_seconds >= 60 ? [t('instance.time', { time: duration(it.played_seconds) })] : []),
    it.last_played ? t('instance.last', { ago: ago(it.last_played) }) : t('instance.never'),
  ]
})
const running = computed(() => {
  const activity = instance.value?.activity
  return activity?.type === 'running' ? activity : undefined
})
</script>

<template>
  <div class="flex h-full min-h-[480px] flex-col gap-4 p-6">
    <LoadGate>
      <StateMessage v-if="!instance" :icon="CircleHelp" :title="t('instance.gone')" :text="t('instance.gone_help')">
        <RouterLink v-slot="{ navigate }" custom :to="{ name: 'library' }">
          <UiButton @click="navigate"><ArrowLeft /> {{ t('nav.library') }}</UiButton>
        </RouterLink>
      </StateMessage>
      <template v-else>
        <header data-instance class="flex flex-wrap items-center gap-4">
          <InstanceIcon :instance :size="72" />
          <div class="min-w-48 flex-1">
            <h1 class="truncate text-2xl">{{ instance.name }}</h1>
            <ul class="mt-1.5 flex flex-wrap gap-1.5">
              <li v-for="fact in facts" :key="fact" class="fact">{{ fact }}</li>
            </ul>
          </div>
          <div class="flex items-center gap-2">
            <InstancePlay :instance />
            <UiButton icon :aria-label="t('instance.options')" @click="openOptions(id)"><Settings /></UiButton>
            <InstanceMenu v-slot="{ toggle, attrs }" :instance>
              <UiButton
                icon
                variant="quiet"
                v-bind="attrs"
                :aria-label="t('instance.actions', { name: instance.name })"
                @click="toggle"
              >
                <Ellipsis />
              </UiButton>
            </InstanceMenu>
          </div>
        </header>
        <p v-if="running?.offline" role="status" class="text-(--warn-text)">{{ t('instance.offline') }}</p>
        <p v-if="running?.rosetta" role="status" class="text-(--warn-text)">{{ t('instance.rosetta') }}</p>
        <CrashCard v-if="instance.crash && !instance.activity" :instance :crash="instance.crash" />
        <PackCard v-if="instance.pack" :instance :pack="instance.pack" />
        <UiTabs v-model="tab" :options="tabs" :label="instance.name" class="self-start" />
        <TabPanel :index="TABS.indexOf(tab)" class="flex min-h-72 flex-1 flex-col">
          <ContentPanel v-if="tab === 'content'" :instance class="min-h-0 flex-1" />
          <WorldsPanel v-else-if="tab === 'worlds'" :key="`worlds/${id}`" :instance class="min-h-0 flex-1" />
          <ServersPanel v-else-if="tab === 'servers'" :key="`servers/${id}`" :instance class="min-h-0 flex-1" />
          <FilesPanel v-else-if="tab === 'files'" :key="`files/${id}`" :instance class="min-h-0 flex-1" />
          <ScreenshotsPanel
            v-else-if="tab === 'screenshots'"
            :key="`screenshots/${id}`"
            :instance
            class="min-h-0 flex-1"
          />
          <LogsPanel v-else :instance class="min-h-0 flex-1" />
        </TabPanel>
      </template>
    </LoadGate>
  </div>
</template>

<style scoped>
.fact {
  border-radius: var(--r-pill);
  padding: 2px 10px;
  background: var(--plain);
  font-size: 12px;
  font-weight: 600;
}
</style>
