<script setup lang="ts">
import { Clock, Ellipsis, ImageDown, RotateCcw } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import type { WornSkin } from '../ipc/bindings'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiMenu from '../ui/UiMenu.vue'
import SkinFigure from './SkinFigure.vue'
import { same, type Outfit } from './wardrobe'

/** The skins that the account had on, the last one first. */
const { worn } = defineProps<{
  list: readonly WornSkin[]
  worn: Outfit | undefined
  /** Name of a skin, if it is one that is kept or comes with the game. */
  nameOf: (outfit: Outfit) => string | undefined
  busy: boolean
}>()
const emit = defineEmits<{ wear: [outfit: Outfit]; keep: [outfit: Outfit]; reset: [] }>()
const { t } = useI18n()
const { ago } = useFormat()
const actions = computed(() => [{ label: t('skins.default'), icon: RotateCcw, action: () => emit('reset') }])
</script>

<template>
  <aside class="list" :aria-label="t('skins.history')">
    <header class="flex items-center gap-2">
      <Clock :size="18" />
      <h2 class="min-w-0 flex-1 text-base">{{ t('skins.history') }}</h2>
      <UiMenu v-if="worn" v-slot="{ toggle, attrs }" :items="actions" :label="t('skins.history')">
        <UiButton icon variant="quiet" v-bind="attrs" :disabled="busy" :aria-label="t('instance.actions', { name: t('skins.current') })" @click="toggle"><Ellipsis /></UiButton>
      </UiMenu>
    </header>
    <StateMessage v-if="!list.length" class="flex-1 content-center" :icon="Clock" :title="t('skins.no_history')" :text="t('skins.no_history_help')" />
    <ul v-else class="grid gap-3">
      <li v-for="(skin, index) in list" :key="`${skin.variant}${skin.texture}`" class="flex items-center gap-3">
        <span class="bust"><SkinFigure :texture="skin.texture" :variant="skin.variant" :pose="3" /></span>
        <div class="min-w-0 flex-1">
          <p class="truncate font-semibold text-strong">{{ nameOf(skin) ?? t('skins.unsaved') }}</p>
          <p class="text-xs text-soft">{{ index === 0 && same(skin, worn) ? t('skins.now') : ago(skin.at) }}</p>
          <button v-if="!same(skin, worn)" type="button" class="again" :disabled="busy" @click="$emit('wear', skin)">{{ t('skins.again') }}</button>
        </div>
        <UiButton v-if="!nameOf(skin)" icon variant="quiet" :aria-label="t('skins.keep')" :title="t('skins.keep')" @click="$emit('keep', skin)"><ImageDown /></UiButton>
      </li>
    </ul>
  </aside>
</template>

<style scoped>
.list {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 14px;
  border-radius: var(--r-panel);
  padding: 16px;
  background: var(--surface-2);
}
.bust {
  width: 54px;
  height: 64px;
  flex: none;
  overflow: hidden;
  border-radius: var(--r-area);
  background: var(--plain);
}
/* Only the head and the chest. */
.bust :deep(canvas) {
  width: 84px;
  height: 126px;
  margin: -8px 0 0 -15px;
}
.again {
  color: var(--accent-text);
  font-size: 13px;
  font-weight: 600;
}
.again:hover {
  text-decoration: underline;
}
.again:disabled {
  opacity: 0.45;
}
</style>
