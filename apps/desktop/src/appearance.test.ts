import { expect, it } from 'vitest'

import { parseAppearance } from './appearance'

const defaults = parseAppearance(null)

it('keeps what was saved', () => {
  const saved = { ...defaults, design: 'basalt', theme: 'oled', performance: true }
  expect(parseAppearance(JSON.stringify(saved))).toEqual(saved)
})

it('takes the default of anything damaged or unknown', () => {
  expect(parseAppearance('{"design":')).toEqual(defaults)
  expect(parseAppearance('null')).toEqual(defaults)
  expect(parseAppearance('{"design":"other","theme":"light"}')).toEqual({
    ...defaults,
    theme: 'light',
  })
})
