import { ref, watchEffect } from 'vue'
import { createI18n } from 'vue-i18n'

import { de } from './de'
import { en } from './en'
import { es } from './es'
import { fr } from './fr'
import { it } from './it'
import { ptBR } from './pt-BR'

const messages = { en, es, 'pt-BR': ptBR, fr, de, it }
export type Locale = keyof typeof messages
export type Language = Locale | 'system'

/** Each one with its own name, which does not change with the language of the app. */
export const languages: Record<Locale, string> = {
  en: 'English',
  es: 'Español',
  'pt-BR': 'Português (Brasil)',
  fr: 'Français',
  de: 'Deutsch',
  it: 'Italiano',
}
const locales = Object.keys(languages) as Locale[]

/** Picks the first supported language the system asks for, or English. */
export function detectLocale(wanted: readonly string[]): Locale {
  for (const language of wanted) {
    const base = language.toLowerCase().split('-')[0]
    // Portuguese of Portugal is closer to the one of Brazil than to English.
    const found = locales.find((locale) => locale.split('-')[0] === base)
    if (found) return found
  }
  return 'en'
}

export const i18n = createI18n({
  legacy: false,
  locale: detectLocale(navigator.languages),
  fallbackLocale: 'en',
  messages,
})

const KEY = 'language'
export const language = ref<Language>('system')

/** Applies the chosen language and remembers it. */
export function startLanguage(): void {
  const saved = localStorage.getItem(KEY)
  const known = locales.find((locale) => locale === saved)
  if (known) language.value = known
  watchEffect(() => {
    localStorage.setItem(KEY, language.value)
    const locale = language.value === 'system' ? detectLocale(navigator.languages) : language.value
    i18n.global.locale.value = locale
    document.documentElement.lang = locale
  })
}
