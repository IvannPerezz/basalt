import { createI18n } from 'vue-i18n'

import { en } from './en'
import { es } from './es'

export type Locale = 'en' | 'es'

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
