<script setup lang="ts">
import { onBeforeUnmount } from 'vue'
import { useI18n } from 'vue-i18n'

import GameOptionsForm from '../instance/GameOptionsForm.vue'
import type { GameOptions } from '../ipc/bindings'
import { useApp } from '../stores/app'
import JavaSettings from './JavaSettings.vue'

/** How the instances without their own options run the game. */
defineProps<{ part: 'java' | 'window' | 'hooks' }>()
const { t } = useI18n()
const app = useApp()

/** The bar of the memory moves faster than it can be saved. */
let timer: ReturnType<typeof setTimeout> | undefined
let waiting: GameOptions | undefined
function save(): void {
  clearTimeout(timer)
  if (waiting) void app.change({ game: waiting })
  waiting = undefined
}
function change(game: GameOptions): void {
  if (!app.settings) return
  app.settings = { ...app.settings, game }
  waiting = game
  clearTimeout(timer)
  timer = setTimeout(save, 300)
}
onBeforeUnmount(save)
</script>

<template>
  <div v-if="app.settings" class="grid gap-7">
    <p class="text-soft">{{ t('options.for_all') }}</p>
    <GameOptionsForm :model-value="app.settings.game" :part @update:model-value="change" />
    <JavaSettings v-if="part === 'java'" />
  </div>
</template>
