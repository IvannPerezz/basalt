import { expect, test } from 'vitest'

import { findAll, kindOf, paint, placeOf } from './editor'

const shades = (line: string, kind: string) =>
  paint(line, kind)
    .filter(({ shade }) => shade !== 'plain')
    .map(({ text, shade }) => `${shade} ${text}`)

test('each kind of file has its colors', () => {
  expect(shades('  "a b": ["x: 1", -2.5, true],', 'json')).toEqual(['key "a b"', 'text "x: 1"', 'value -2.5', 'value true'])
  expect(shades('level.seed=12', 'properties')).toEqual(['key level.seed', 'value 12'])
  expect(shades('# x = 1', 'toml')).toEqual(['note # x = 1'])
  expect(shades('[mods.a]', 'toml')).toEqual(['key [mods.a]'])
  expect(shades('url: http://a.b:80', 'yml')[0]).toBe('key url')
  expect(shades('a=1', '')).toEqual([])
  expect([kindOf('config/a.JSON'), kindOf('a.java'), kindOf('options.txt')]).toEqual(['json', '', 'txt'])
})

test('painting never changes the text', () => {
  for (const line of ['', '\t{"a":{"b":[1,2]}}', 'a = "sin cerrar', "it's = 'x' # no", 'x'.repeat(3000)]) {
    for (const kind of ['json', 'toml', 'txt', '']) {
      expect(paint(line, kind).map(({ text }) => text).join('')).toBe(line)
    }
  }
})

test('search finds every place', () => {
  const text = 'Uno\ndos UNO\n\n(uno)'
  const found = findAll(text, 'uno')
  expect(found.map((index) => placeOf(text, index))).toEqual([
    { line: 0, column: 0 },
    { line: 1, column: 4 },
    { line: 3, column: 1 },
  ])
  expect(findAll(text, '(uno)')).toHaveLength(1)
  expect(findAll(text, '')).toEqual([])
  expect(findAll('aaaa', 'a', 2)).toHaveLength(2)
})
