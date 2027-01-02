import { describe, expect, it } from 'vitest'

import { detectLocale, i18n, languages, type Locale } from '.'

describe('detectLocale', () => {
  it.each([
    [['es-ES', 'en'], 'es'],
    [['ca-ES', 'es'], 'es'],
    [['en-GB', 'es'], 'en'],
    [['pt-PT'], 'pt-BR'],
    [['de-AT'], 'de'],
    [['ja-JP'], 'en'],
    [[], 'en'],
  ])('%j -> %s', (wanted, expected) => {
    expect(detectLocale(wanted)).toBe(expected)
  })
})

it('interpolates the version in each language', () => {
  const { t } = i18n.global
  expect(t('app.version', { version: '1.2' }, { locale: 'es' })).toBe('Versión 1.2')
  expect(t('app.version', { version: '1.2' }, { locale: 'en' })).toBe('Version 1.2')
})

/** The texts of a language by their path. */
function flat(value: unknown, path = ''): [string, string][] {
  if (typeof value === 'string') return [[path, value]]
  return Object.entries(value as object).flatMap(([key, inner]) => flat(inner, path ? `${path}.${key}` : key))
}
const values = (text: string) => [...new Set(text.match(/\{\w+\}/g))].sort().join()

it.each(Object.keys(languages) as Locale[])('%s has the same values and plurals as English', (locale) => {
  const english = new Map(flat(i18n.global.messages.value.en))
  const texts = flat(i18n.global.messages.value[locale])
  expect(texts).toHaveLength(english.size)
  const wrong = texts.filter(([path, text]) => {
    const original = english.get(path) ?? ''
    return !text.trim() || values(text) !== values(original) || text.split(' | ').length !== original.split(' | ').length
  })
  expect(wrong).toEqual([])
})
