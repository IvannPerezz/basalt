import { describe, expect, it } from 'vitest'

import { detectLocale, i18n } from '.'

describe('detectLocale', () => {
  it.each([
    [['es-ES', 'en'], 'es'],
    [['ca-ES', 'es'], 'es'],
    [['en-GB', 'es'], 'en'],
    [['fr-FR'], 'en'],
    [[], 'en'],
  ])('%j -> %s', (languages, expected) => {
    expect(detectLocale(languages)).toBe(expected)
  })
})

it('interpolates the version in both languages', () => {
  const { t } = i18n.global
  expect(t('app.version', { version: '1.2' }, { locale: 'es' })).toBe('Versión 1.2')
  expect(t('app.version', { version: '1.2' }, { locale: 'en' })).toBe('Version 1.2')
})
