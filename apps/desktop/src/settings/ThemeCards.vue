<script setup lang="ts">
import { useId } from 'vue'
import { useI18n } from 'vue-i18n'

import { appearance, type Theme } from '../appearance'
import { vPress } from '../motion'

/** The themes, each one with a small drawing of how the app looks with it. */
const { t } = useI18n()
const group = useId()
const themes: Theme[] = ['oled', 'dark', 'light', 'system']
</script>

<template>
  <fieldset class="grid grid-cols-4 gap-3">
    <legend class="mb-3 text-base font-semibold text-strong">{{ t('appearance.theme.label') }}</legend>
    <label v-for="theme in themes" :key="theme" v-press class="card" :class="{ on: appearance.theme === theme }">
      <input v-model="appearance.theme" type="radio" :name="group" :value="theme">
      <span class="scene" aria-hidden="true">
        <span v-for="look in theme === 'system' ? ['light', 'dark'] : [theme]" :key="look" class="look" :class="[look, { half: theme === 'system' }]">
          <span class="box"><i /><b /><b /></span>
        </span>
      </span>
      <span class="name"><span class="dot" />{{ t(`appearance.theme.${theme}`) }}</span>
    </label>
  </fieldset>
</template>

<style scoped>
.card {
  position: relative;
  overflow: hidden;
  border-radius: var(--r-card);
  background: var(--plain);
  box-shadow: inset 0 0 0 1px var(--plain-line);
  transition: background-color 0.15s;
}
.card:hover {
  background: var(--plain-hover);
}
/* Over the drawing. */
.card::after {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  pointer-events: none;
}
.card.on::after {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.card input {
  position: absolute;
  opacity: 0;
}
.card:has(:focus-visible) {
  outline: 2px solid var(--text-strong);
  outline-offset: 2px;
}
.scene {
  position: relative;
  display: block;
  height: 96px;
}
.look {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  background: var(--back);
}
.look.half.light {
  clip-path: polygon(0 0, 100% 0, 0 100%);
}
.look.half.dark {
  clip-path: polygon(100% 0, 100% 100%, 0 100%);
}
.look.oled {
  --back: #000;
  --front: #141417;
  --shape: #2a2a30;
  --line: #b9c2cd;
}
.look.dark {
  --back: #16181c;
  --front: #27292e;
  --shape: #3a3d44;
  --line: #b9c2cd;
}
.look.light {
  --back: #e6e6e6;
  --front: #fff;
  --shape: #d6d8dc;
  --line: #3a3e44;
}
.box {
  display: grid;
  width: 74%;
  grid-template-columns: 26px 1fr;
  gap: 6px 9px;
  border-radius: 10px;
  padding: 11px;
  background: var(--front);
}
.box i {
  height: 26px;
  grid-row: span 2;
  border-radius: 7px;
  background: var(--shape);
}
.box b {
  height: 7px;
  align-self: center;
  border-radius: 4px;
  background: var(--line);
}
.box b:last-child {
  width: 60%;
  background: var(--accent);
}
.name {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  font-weight: 600;
}
.on .name {
  color: var(--text-strong);
}
.dot {
  width: 14px;
  height: 14px;
  flex: none;
  border-radius: 50%;
  box-shadow: inset 0 0 0 1.5px var(--text-soft);
}
.on .dot {
  box-shadow: inset 0 0 0 4px var(--accent-text);
}
</style>
