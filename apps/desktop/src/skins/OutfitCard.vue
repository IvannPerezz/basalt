<script setup lang="ts">
import { Ellipsis, Star } from '@lucide/vue'
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { vPress } from '../motion'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import SkinFigure from './SkinFigure.vue'
import { clothes } from './snapshot'
import type { Outfit } from './wardrobe'

/** A player on its stand. The skins of the game cannot be favorites nor have a menu. */
const { outfit, name, favorite = undefined, actions = [] } = defineProps<{
  outfit: Outfit
  name: string
  detail: string
  pose: number
  cape?: string | null | undefined
  worn?: boolean
  favorite?: boolean | undefined
  actions?: readonly MenuItem[]
  busy?: boolean
}>()
defineEmits<{ open: []; wear: []; favorite: [] }>()
const { t } = useI18n()

const light = ref<string>()
watch(
  () => outfit.texture,
  async (texture) => {
    // Without it, the light has no color.
    const color = await clothes(texture).catch(() => undefined)
    if (texture === outfit.texture) light.value = color
  },
  { immediate: true },
)
</script>

<template>
  <article class="card" :class="{ worn }" :style="{ '--light': light }">
    <button v-press type="button" class="pick" :aria-label="name" @click="$emit('open')">
      <SkinFigure class="figure" :texture="outfit.texture" :variant="outfit.variant" :cape :pose />
      <svg class="stand" viewBox="0 0 180 46" aria-hidden="true">
        <path class="edge" d="M0 14V30L45 46H135L180 30V14L135 30H45Z" />
        <path class="top" d="M0 14L45 0H135L180 14L135 30H45Z" />
      </svg>
      <span class="name">{{ name }}</span>
      <span class="detail">{{ detail }}</span>
    </button>
    <span v-if="worn" class="tag">{{ t('skins.worn') }}</span>
    <UiButton v-else class="wear" :disabled="busy" :aria-label="t('skins.wear_it', { name })" @click="$emit('wear')">{{ t('skins.wear') }}</UiButton>
    <UiButton
      v-if="favorite !== undefined"
      icon
      variant="quiet"
      class="star"
      :class="{ on: favorite }"
      :aria-label="t('skins.favorite', { name })"
      :aria-pressed="favorite"
      @click="$emit('favorite')"
    >
      <Star />
    </UiButton>
    <UiMenu v-if="actions.length" v-slot="{ toggle, attrs }" :items="actions" :label="t('instance.actions', { name })">
      <UiButton icon variant="quiet" class="more" v-bind="attrs" :aria-label="t('instance.actions', { name })" @click="toggle"><Ellipsis /></UiButton>
    </UiMenu>
  </article>
</template>

<style scoped>
.card {
  position: relative;
  min-width: 0;
  overflow: hidden;
  border-radius: var(--r-panel);
  background: radial-gradient(170px 190px at 50% 50%, color-mix(in srgb, var(--light, var(--surface-5)) 30%, transparent), transparent) var(--surface-2);
}
.card:hover {
  background-color: var(--surface-3);
}
.card.worn {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.pick {
  display: grid;
  width: 100%;
  justify-items: center;
  border-radius: inherit;
  padding: 26px 10px 16px;
}
.figure {
  z-index: 1;
  width: 150px;
  height: 214px;
  margin-bottom: -28px;
}
.stand {
  width: 132px;
}
.edge {
  fill: color-mix(in srgb, var(--surface-5), black 30%);
}
.top {
  fill: var(--surface-5);
  stroke: var(--plain-line);
}
.worn .top {
  stroke: var(--accent);
}
.name,
.detail {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.name {
  margin-top: 8px;
  color: var(--text-strong);
  font-weight: 700;
}
.detail {
  color: var(--text-soft);
  font-size: 13px;
}
.star,
.more {
  position: absolute;
  z-index: 2;
  top: 6px;
}
.star {
  left: 6px;
}
.more {
  right: 6px;
}
.star.on {
  color: var(--warn-text);
}
.star.on :deep(svg) {
  fill: currentcolor;
}
.tag {
  position: absolute;
  z-index: 2;
  top: 13px;
  left: 46px;
  border-radius: var(--r-pill);
  padding: 1px 10px;
  background: color-mix(in srgb, var(--accent) 22%, var(--surface-2));
  color: var(--accent-text);
  font-size: 12px;
  font-weight: 600;
  pointer-events: none;
}
/* In the place of the detail, when the card is being looked at. */
.wear {
  position: absolute;
  z-index: 2;
  right: 0;
  bottom: 12px;
  left: 0;
  width: max-content;
  margin: auto;
  background: var(--surface-5);
  opacity: 0;
}
.card:hover .wear,
.wear:focus-visible {
  opacity: 1;
}
@media (hover: none) {
  .wear {
    opacity: 1;
  }
}
</style>
