import { ref, watchEffect } from 'vue'
import { createI18n } from 'vue-i18n'

import { en } from './en'
import { es } from './es'

export type Locale = 'en' | 'es'
export type Language = Locale | 'system'

/** Picks the first supported language the system asks for, or English. */
export function detectLocale(languages: readonly string[]): Locale {
  for (const language of languages) {
    const base = language.toLowerCase().split('-')[0]
    if (base === 'es' || base === 'en') return base
  }
  return 'en'
}

export const i18n = createI18n({
  legacy: false,
  locale: detectLocale(navigator.languages),
  fallbackLocale: 'en',
  messages: { en, es },
})

const KEY = 'language'
export const language = ref<Language>('system')

/** Applies the chosen language and remembers it. */
export function startLanguage(): void {
  const saved = localStorage.getItem(KEY)
  if (saved === 'en' || saved === 'es') language.value = saved
  watchEffect(() => {
    localStorage.setItem(KEY, language.value)
    const locale = language.value === 'system' ? detectLocale(navigator.languages) : language.value
    i18n.global.locale.value = locale
    document.documentElement.lang = locale
  })
}
