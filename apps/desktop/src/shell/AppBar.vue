<script setup lang="ts">
import { ChevronLeft, ChevronRight, CloudOff, Square, X } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'

import AccountButton from '../accounts/AccountButton.vue'
import InstanceIcon from '../instance/InstanceIcon.vue'
import { useApp } from '../stores/app'
import { useInstances } from '../stores/instances'
import { useServers } from '../stores/servers'
import DownloadIndicator from '../ui/DownloadIndicator.vue'
import ProgressBar from '../ui/ProgressBar.vue'
import TitleBar from '../ui/TitleBar.vue'
import UiButton from '../ui/UiButton.vue'
import UiPopover from '../ui/UiPopover.vue'
import { setDownloadTarget } from './downloads'
import { pageTitle } from './title'

const { t } = useI18n()
const app = useApp()
const instances = useInstances()
const servers = useServers()
const route = useRoute()
const router = useRouter()

// The router keeps the position of each entry, which says if there is somewhere to go.
const place = ref({ back: false, forward: false })
const stop = router.afterEach(() => {
  const state = history.state as { back?: unknown; forward?: unknown } | null
  place.value = { back: Boolean(state?.back), forward: Boolean(state?.forward) }
})
onBeforeUnmount(stop)

const crumbs = computed(() => {
  if (route.name === 'instance') {
    const name = instances.byId(String(route.params.id))?.name ?? ''
    return [{ text: t('nav.library'), to: { name: 'library' } }, { text: name }]
  }
  if (route.name === 'server') {
    const name = servers.byId(String(route.params.id))?.name ?? ''
    return [{ text: t('nav.servers'), to: { name: 'servers' } }, { text: name }]
  }
  if (route.name === 'settings') return [{ text: t('nav.settings') }]
  if (route.name === 'discover') return [{ text: t('nav.discover') }]
  if (route.name === 'project') {
    return [{ text: t('nav.discover'), to: { name: 'discover' } }, { text: pageTitle.value }]
  }
  if (route.name === 'screenshots' || route.name === 'skins' || route.name === 'servers') return [{ text: t(`nav.${route.name}`) }]
  return [{ text: t(route.name === 'library' ? 'nav.library' : 'nav.home') }]
})

const indicator = useTemplateRef('indicator')
onMounted(() => setDownloadTarget((source) => indicator.value?.receive(source) ?? Promise.resolve()))
onBeforeUnmount(() => setDownloadTarget(undefined))
</script>

<template>
  <TitleBar>
    <div class="flex">
      <UiButton icon variant="quiet" :aria-label="t('nav.back')" :disabled="!place.back" @click="router.back()">
        <ChevronLeft />
      </UiButton>
      <UiButton
        icon
        variant="quiet"
        :aria-label="t('nav.forward')"
        :disabled="!place.forward"
        @click="router.forward()"
      >
        <ChevronRight />
      </UiButton>
    </div>
    <nav :aria-label="t('nav.path')" class="min-w-0" data-tauri-drag-region>
      <ol class="flex items-center gap-1.5 font-semibold" data-tauri-drag-region>
        <li
          v-for="(crumb, i) in crumbs"
          :key="i"
          class="flex min-w-0 items-center gap-1.5"
          data-tauri-drag-region
        >
          <ChevronRight v-if="i > 0" :size="14" class="flex-none text-soft" />
          <RouterLink v-if="crumb.to" :to="crumb.to" class="text-soft hover:text-strong">
            {{ crumb.text }}
          </RouterLink>
          <span v-else class="truncate text-strong" aria-current="page" data-tauri-drag-region>
            {{ crumb.text }}
          </span>
        </li>
      </ol>
    </nav>
    <template #end>
      <span v-if="!app.online" class="flex items-center gap-1.5 text-soft" role="status">
        <CloudOff :size="15" /> {{ t('state.offline') }}
      </span>

      <UiPopover v-if="instances.running.length" :label="t('running.title')">
        <template #default="{ toggle, attrs }">
          <button type="button" class="state" v-bind="attrs" @click="toggle">
            <i />
            {{
              instances.running.length === 1
                ? instances.running[0]?.name
                : t('running.count', { count: instances.running.length })
            }}
          </button>
        </template>
        <template #panel>
          <h2 class="mb-2 px-1">{{ t('running.title') }}</h2>
          <ul class="grid gap-1">
            <li v-for="instance in instances.running" :key="instance.id" class="flex items-center gap-2.5 p-1">
              <InstanceIcon :instance :size="32" />
              <RouterLink
                :to="{ name: 'instance', params: { id: instance.id } }"
                class="min-w-0 flex-1 truncate font-semibold text-strong"
              >
                {{ instance.name }}
              </RouterLink>
              <UiButton
                icon
                :aria-label="t('running.stop', { name: instance.name })"
                @click="instances.stop(instance.id)"
              >
                <Square fill="currentColor" />
              </UiButton>
            </li>
          </ul>
        </template>
      </UiPopover>

      <UiPopover :label="t('downloads.title')">
        <template #default="{ toggle, attrs }">
          <button
            type="button"
            class="rounded-(--r-pill)"
            v-bind="attrs"
            :aria-label="t('downloads.count', { count: instances.busy.length })"
            @click="toggle"
          >
            <DownloadIndicator
              ref="indicator"
              :count="instances.busy.length"
              :label="t('downloads.count', { count: instances.busy.length })"
            />
          </button>
        </template>
        <template #panel>
          <h2 class="mb-2 px-1">{{ t('downloads.title') }}</h2>
          <p v-if="!instances.busy.length" class="px-1 pb-1">{{ t('downloads.empty') }}</p>
          <ul v-else class="grid gap-1">
            <li v-for="instance in instances.busy" :key="instance.id" class="flex items-center gap-2.5 p-1">
              <InstanceIcon :instance :size="36" />
              <div class="min-w-0 flex-1">
                <p class="truncate font-semibold text-strong">{{ instance.name }}</p>
                <ProgressBar
                  class="mt-1.5"
                  :value="instances.progress(instance)"
                  :label="t('downloads.of', { name: instance.name })"
                />
              </div>
              <UiButton
                icon
                variant="quiet"
                :aria-label="t('downloads.cancel', { name: instance.name })"
                @click="instances.stop(instance.id)"
              >
                <X />
              </UiButton>
            </li>
          </ul>
        </template>
      </UiPopover>

      <AccountButton />
    </template>
  </TitleBar>
</template>

<style scoped>
.state {
  display: flex;
  max-width: 200px;
  height: 28px;
  align-items: center;
  gap: 7px;
  overflow: hidden;
  border-radius: var(--r-pill);
  padding: 0 11px;
  background: var(--plain);
  color: var(--text-strong);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}
.state:hover {
  background: var(--plain-hover);
}
.state i {
  width: 8px;
  height: 8px;
  flex: none;
  border-radius: 50%;
  background: var(--good-text);
}
</style>
