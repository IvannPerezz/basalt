import { expect, it } from 'vitest'

import { readHex, toHex, toHsv } from './color'

it('goes from one form of a color to the other', () => {
  for (const color of ['#000000', '#ffffff', '#ff0000', '#00ff00', '#0000ff', '#c2410c', '#2b2a8c', '#0b6e8f']) {
    expect(toHex(toHsv(color))).toBe(color)
  }
  expect(toHsv('#808080', 210)[0]).toBe(210)
})

it('reads what people write', () => {
  expect(readHex(' F80 ')).toBe('#ff8800')
  expect(readHex('#C2410C')).toBe('#c2410c')
  expect(readHex('#c2410')).toBeNull()
  expect(readHex('red')).toBeNull()
})
