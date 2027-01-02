<script setup lang="ts">
import { Languages, Search } from '@lucide/vue'
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import { language, languages, type Language, type Locale } from '../i18n'
import { vPress } from '../motion'
import StateMessage from '../ui/StateMessage.vue'
import FlagIcon from './FlagIcon.vue'

/** Each language with its own name and the one it has in the language of the app. */
const { t, locale } = useI18n()
const group = useId()
const search = ref('')
/** It is shown between brackets, so it cannot have its own. */
const withoutBrackets = (name: string) => name.replace(/\s*\((.+)\)/, ', $1')
const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

const all = computed(() => {
  const names = new Intl.DisplayNames(locale.value, { type: 'language' })
  const known = (Object.entries(languages) as [Locale, string][])
    .map(([value, name]) => ({ value: value as Language, name, here: withoutBrackets(names.of(value) ?? '') }))
    .sort((a, b) => a.name.localeCompare(b.name))
  return [{ value: 'system' as Language, name: t('appearance.theme.system'), here: '' }, ...known]
})
const shown = computed(() => {
  const words = plain(search.value.trim())
  return all.value.filter(({ name, here }) => plain(`${name} ${here}`).includes(words))
})
</script>

<template>
  <div class="grid gap-4">
    <label class="field">
      <Search class="size-4 flex-none text-soft" />
      <input v-model="search" type="search" :placeholder="t('state.search')" :aria-label="t('state.search')">
    </label>
    <StateMessage v-if="!shown.length" :icon="Languages" :title="t('library.nothing')" text="" />
    <fieldset v-else class="grid gap-1.5">
      <legend class="sr-only">{{ t('settings.language') }}</legend>
      <label v-for="{ value, name, here } in shown" :key="value" v-press class="one" :class="{ on: language === value }">
        <input v-model="language" type="radio" :name="group" :value>
        <Languages v-if="value === 'system'" :size="22" class="mx-[3px] flex-none text-soft" />
        <FlagIcon v-else :locale="value" />
        <span class="min-w-0 flex-1">
          <span class="font-semibold text-strong">{{ name }}</span>
          <span v-if="here && here.toLowerCase() !== name.toLowerCase()" class="ml-1.5 text-soft">({{ here }})</span>
        </span>
        <span class="dot" />
      </label>
    </fieldset>
  </div>
</template>

<style scoped>
.one {
  position: relative;
  display: flex;
  min-height: 46px;
  align-items: center;
  gap: 14px;
  border-radius: var(--r-card);
  padding: 8px 16px;
  background: var(--plain);
  transition: background-color 0.15s;
}
.one:hover {
  background: var(--plain-hover);
}
.one.on {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.one:has(:focus-visible) {
  outline: 2px solid var(--text-strong);
  outline-offset: 2px;
}
.one input {
  position: absolute;
  opacity: 0;
}
.dot {
  width: 16px;
  height: 16px;
  flex: none;
  border-radius: 50%;
  box-shadow: inset 0 0 0 1.5px var(--text-soft);
}
.on .dot {
  box-shadow: inset 0 0 0 5px var(--accent-text);
}
</style>
