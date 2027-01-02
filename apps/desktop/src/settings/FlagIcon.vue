<script setup lang="ts">
import type { Locale } from '../i18n'

/** Simple drawings of our own: Windows has no flags among its emojis. */
defineProps<{ locale: Locale }>()
const stripes = [0, 1, 2, 3, 4, 5, 6]
</script>

<template>
  <svg viewBox="0 0 28 20" class="flag" aria-hidden="true">
    <template v-if="locale === 'en'">
      <path fill="#fff" d="M0 0h28v20H0z" />
      <rect v-for="i in stripes" :key="i" :y="(i * 40) / 13" width="28" :height="20 / 13" fill="#b9263b" />
      <path fill="#2f3b6d" d="M0 0h13v10.77H0z" />
      <template v-for="y in 3" :key="y">
        <circle v-for="x in 4" :key="x" :cx="x * 2.6" :cy="y * 2.7" r=".7" fill="#fff" />
      </template>
    </template>
    <template v-else-if="locale === 'es'">
      <path fill="#c5192d" d="M0 0h28v20H0z" />
      <path fill="#ffc72c" d="M0 5h28v10H0z" />
      <path fill="#a3182a" d="M6.5 7.5h4v3.6a2 2 0 0 1-4 0z" />
    </template>
    <template v-else-if="locale === 'pt-BR'">
      <path fill="#1a9b48" d="M0 0h28v20H0z" />
      <path fill="#fedd1c" d="m14 2.4 11 7.6-11 7.6L3 10z" />
      <circle cx="14" cy="10" r="4.3" fill="#24397f" />
      <path fill="none" stroke="#fff" stroke-width=".9" d="M9.9 9.2c2.9-.6 5.8.2 8.1 2.2" />
    </template>
    <template v-else-if="locale === 'fr'">
      <path fill="#26408f" d="M0 0h9.34v20H0z" />
      <path fill="#fff" d="M9.33 0h9.34v20H9.33z" />
      <path fill="#dc3545" d="M18.67 0H28v20h-9.33z" />
    </template>
    <template v-else-if="locale === 'de'">
      <path fill="#1b1b1b" d="M0 0h28v6.67H0z" />
      <path fill="#d61f26" d="M0 6.67h28v6.67H0z" />
      <path fill="#ffce1f" d="M0 13.33h28V20H0z" />
    </template>
    <template v-else>
      <path fill="#1f9150" d="M0 0h9.34v20H0z" />
      <path fill="#fff" d="M9.33 0h9.34v20H9.33z" />
      <path fill="#cf3440" d="M18.67 0H28v20h-9.33z" />
    </template>
  </svg>
</template>

<style scoped>
.flag {
  width: 28px;
  height: 20px;
  flex: none;
  border-radius: 4px;
  box-shadow: 0 0 0 1px var(--plain-line);
}
</style>
