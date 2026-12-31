import { expect, test } from 'vitest'

import { pixelText } from './pixelLetters'

test('each letter of a name of the game has its pixels', () => {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_'
  const drawn = [...letters].map((letter) => pixelText(letter)?.path)
  expect(drawn).not.toContain(undefined)
  expect(new Set(drawn).size).toBe(letters.length)
})

test('letters go one after the other, with a pixel between them', () => {
  expect(pixelText('i')).toEqual({ path: 'M0 0h1v1h-1zM0 2h1v1h-1zM0 3h1v1h-1zM0 4h1v1h-1zM0 5h1v1h-1zM0 6h1v1h-1z', width: 1 })
  expect(pixelText('Il_')?.width).toBe(3 + 1 + 2 + 1 + 5)
})

test('a text with something else is not drawn', () => {
  for (const text of ['', 'Iván', 'a b', 'toString ']) expect(pixelText(text)).toBeUndefined()
})
