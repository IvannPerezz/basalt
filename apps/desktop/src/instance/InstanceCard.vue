<script setup lang="ts">
import { Download, Ellipsis, LoaderCircle, Play, Square } from '@lucide/vue'
import { computed, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { appearance } from '../appearance'
import { useFormat } from '../format'
import type { InstanceView } from '../ipc/bindings'
import { motionOf } from '../motion'
import { flyToDownloads } from '../shell/downloads'
import { playState, useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import InstanceIcon from './InstanceIcon.vue'
import InstanceMenu from './InstanceMenu.vue'
import { describe } from './loaders'

const { instance } = defineProps<{ instance: InstanceView }>()
const { t } = useI18n()
const { ago } = useFormat()
const instances = useInstances()
const card = useTemplateRef('card')

const state = computed(() => playState(instance))
const status = computed(() => {
  if (state.value === 'installing') {
    return t('play.installing', { percent: Math.round(instances.progress(instance) * 100) })
  }
  if (state.value === 'starting') return t('play.starting')
  if (state.value === 'running') return t('running.now')
  return instance.last_played ? ago(instance.last_played) : t('instance.never')
})
const action = computed(() => {
  if (state.value === 'install') return { icon: Download, label: t('play.install') }
  if (state.value === 'play') return { icon: Play, label: t('play.play') }
  return { icon: state.value === 'running' ? Square : LoaderCircle, label: t('play.stop') }
})

function act(): void {
  if (state.value === 'install') {
    flyToDownloads(card.value?.querySelector('[data-icon]'))
    void instances.install(instance.id)
  } else if (state.value === 'play') void instances.play(instance.id)
  else void instances.stop(instance.id)
}
const lift = (up: boolean) => {
  if (card.value) void motionOf(card.value).to({ y: up && appearance.design === 'glass' ? -3 : 0 }, 'ui')
}
</script>

<template>
  <InstanceMenu v-slot="{ toggle, openAt, attrs }" :instance>
    <!-- The list moves the outer box and the pointer the inner one. -->
    <article @contextmenu="openAt">
      <div ref="card" class="card" @pointerenter="lift(true)" @pointerleave="lift(false)">
        <InstanceIcon :instance :size="52" />
        <div class="min-w-0 flex-1">
          <h3 class="truncate text-base">
            <RouterLink class="go" :to="{ name: 'instance', params: { id: instance.id } }" draggable="false">
              {{ instance.name }}
            </RouterLink>
          </h3>
          <p class="truncate">{{ describe(instance) }}</p>
          <p class="truncate text-xs text-soft tabular-nums">{{ status }}</p>
        </div>
        <div class="actions">
          <UiButton
            icon
            :variant="state === 'play' ? 'primary' : state === 'running' ? 'danger' : 'plain'"
            :aria-label="`${action.label}: ${instance.name}`"
            @click="act"
          >
            <component
              :is="action.icon"
              :class="{ 'animate-spin': action.icon === LoaderCircle }"
              :fill="state === 'play' || state === 'running' ? 'currentColor' : 'none'"
            />
          </UiButton>
          <UiButton
            icon
            variant="quiet"
            v-bind="attrs"
            :aria-label="t('instance.actions', { name: instance.name })"
            @click="toggle"
          >
            <Ellipsis />
          </UiButton>
        </div>
      </div>
    </article>
  </InstanceMenu>
</template>

<style scoped>
.card {
  position: relative;
  display: flex;
  align-items: center;
  gap: 14px;
  border-radius: var(--r-card);
  padding: 14px;
  background: var(--surface-3);
  transition: background-color 0.15s;
}
.card:hover {
  background: var(--surface-4);
}
/* The whole card opens the instance, and the buttons stay over that. */
.go::after {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  content: '';
}
.go:focus-visible {
  outline: none;
}
.go:focus-visible::after {
  border-radius: var(--r-card);
  outline: 2px solid var(--accent-text);
  outline-offset: 2px;
}
.actions {
  position: relative;
  display: flex;
  gap: 4px;
}
</style>
