import { describe, expect, it } from 'vitest'

import { en } from '../i18n/en'
import { es } from '../i18n/es'
import { bounds, views } from './isometric'
import { crc32, noteOf, withNote } from './note'
import { colorOf, gradientLine, letterOf, plain, readRecipe } from './recipe'
import { symbols, texturesOf } from './symbols'

const PIXEL =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='

describe('icons', () => {
  it('remember how they were made', () => {
    const recipe = { ...plain('Ñandú'), letters: 'Ñ🧱', colors: ['#112233', '#445566'] as [string, string], symbol: 'tnt' }
    const picture = withNote(PIXEL, JSON.stringify(recipe))
    expect(readRecipe(noteOf(picture) ?? '')).toEqual(recipe)
    expect(noteOf(PIXEL)).toBeNull()
    expect(noteOf('https://example.com/a.png')).toBeNull()
    expect(crc32(new TextEncoder().encode('IEND'))).toBe(0xae426082)
  })

  it('do not trust what a file says', () => {
    expect(readRecipe('{')).toBeNull()
    expect(readRecipe('null')).toBeNull()
    expect(readRecipe(JSON.stringify({ ...plain('a'), colors: ['url(x)'] }))).toBeNull()
    expect(readRecipe(JSON.stringify({ ...plain('a'), colors: [] }))).toBeNull()
    expect(readRecipe(JSON.stringify({ ...plain('a'), letters: 'ABCDE' }))?.letters).toBe('ABC')
  })

  it('start from what was already seen', () => {
    expect(colorOf('')).toMatch(/^#[0-9a-f]{6}$/)
    expect(colorOf('Survival')).not.toBe(colorOf('Creative'))
    expect(letterOf('  ñu')).toBe('Ñ')
    expect(letterOf('')).toBe('?')
  })

  it('draw gradients and blocks where they have to be', () => {
    expect(gradientLine(90, 100).map(Math.round)).toEqual([0, 50, 100, 50])
    expect(gradientLine(135, 100).map(Math.round)).toEqual([0, 0, 100, 100])
    const { left, top, width, height } = bounds([{ at: [0, 0, 0], size: [16, 16, 16] }], views.blocks)
    expect(left).toBe(0)
    // The edges of an isometric block rise 30 degrees.
    expect(-top / (width / 2)).toBeCloseTo(Math.tan(Math.PI / 6), 3)
    expect(height / width).toBeCloseTo(2 / Math.sqrt(3), 3)
  })

  it('have a name for each drawing, in both languages', () => {
    const ids = symbols.map(({ id }) => id).sort()
    expect(new Set(ids).size).toBe(ids.length)
    expect(Object.keys(en.icon.symbols).sort()).toEqual(ids)
    expect(Object.keys(es.icon.symbols).sort()).toEqual(ids)
    expect(symbols.every((symbol) => texturesOf(symbol).length)).toBe(true)
  })
})
