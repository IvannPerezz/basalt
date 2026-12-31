<script setup lang="ts">
import { Clock } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import type { WornSkin } from '../ipc/bindings'
import { vPress } from '../motion'
import SkinFigure from './SkinFigure.vue'
import { same, type Outfit } from './wardrobe'

/** The skins that the account had on, the last one first. */
defineProps<{
  list: readonly WornSkin[]
  worn: Outfit | undefined
  picked: Outfit | undefined
  /** Name of a skin, if it is one that is kept or comes with the game. */
  nameOf: (outfit: Outfit) => string | undefined
}>()
defineEmits<{ pick: [outfit: Outfit] }>()
const { t } = useI18n()
const { ago } = useFormat()
</script>

<template>
  <section class="worn">
    <h2 class="flex items-center gap-2 px-2 text-sm"><Clock :size="17" /> {{ t('skins.history') }}</h2>
    <ul class="grid min-h-0 content-start gap-1 overflow-y-auto">
      <li v-for="skin in list" :key="`${skin.variant}${skin.texture}`">
        <button v-press type="button" class="one" :class="{ on: same(skin, picked) }" :aria-pressed="same(skin, picked)" @click="$emit('pick', skin)">
          <span class="bust"><SkinFigure :texture="skin.texture" :variant="skin.variant" /></span>
          <span class="min-w-0">
            <span class="block truncate font-semibold text-strong">{{ nameOf(skin) ?? t('skins.unsaved') }}</span>
            <span class="block text-xs" :class="same(skin, worn) ? 'font-semibold text-accent-text' : 'text-soft'">{{ same(skin, worn) ? t('skins.now') : ago(skin.at) }}</span>
          </span>
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.worn {
  display: flex;
  width: min(230px, 100%);
  min-height: 0;
  flex-direction: column;
  gap: 8px;
}
.one {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 11px;
  border-radius: var(--r-card);
  padding: 6px 10px 6px 8px;
  text-align: left;
}
.one:hover,
.one.on {
  background: var(--plain);
}
.bust {
  width: 44px;
  height: 50px;
  flex: none;
  overflow: hidden;
  border-radius: var(--r-area);
  background: var(--plain);
}
.bust :deep(canvas) {
  width: 66px;
  height: 99px;
  margin: -5px 0 0 -11px;
}
</style>
