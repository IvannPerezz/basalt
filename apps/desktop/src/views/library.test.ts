import { expect, test } from 'vitest'

import type { InstanceView } from '../ipc/bindings'
import { arrange, parseSizes } from './library'

const make = (name: string, more: Partial<InstanceView> = {}): InstanceView => ({
  id: name,
  name,
  game: '26.4.1',
  options: {},
  installed: true,
  created_at: 1,
  played_seconds: 0,
  ...more,
})
const all = [
  make('Técnico', { loader: { kind: 'forge', version: '1' }, last_played: 50 }),
  make('Mundo 10', { group: 'Amigos', played_seconds: 9 }),
  make('Mundo 2', { group: 'Amigos', created_at: 90 }),
]
const names = (options: Partial<Parameters<typeof arrange>[1]>) =>
  arrange(all, { search: '', order: 'name', loaders: [], ...options }).map(({ name, items }) => [
    name,
    ...items.map((i) => i.name),
  ])

test('groups come first and names follow their numbers', () => {
  expect(names({})).toEqual([
    ['Amigos', 'Mundo 2', 'Mundo 10'],
    ['', 'Técnico'],
  ])
  expect(names({ order: 'played' })[0]).toEqual(['Amigos', 'Mundo 10', 'Mundo 2'])
})

test('the search ignores accents and looks at the loader and version too', () => {
  expect(names({ search: 'tecnico' })).toEqual([['', 'Técnico']])
  expect(names({ search: 'forge 26.4' })).toEqual([['', 'Técnico']])
  expect(names({ search: 'mundo', loaders: ['forge'] })).toEqual([])
})

test('a saved size is one of the offered ones', () => {
  expect(parseSizes(null)).toEqual({ columns: 100, rows: 100, tiles: 100 })
  expect(parseSizes('{"tiles":140,"rows":999,"columns":"70"}')).toEqual({ columns: 100, rows: 100, tiles: 140 })
  expect(parseSizes('{')).toEqual(parseSizes(null))
})
