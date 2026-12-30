import { expect, test } from 'vitest'

import type { ContentVersion } from '../ipc/bindings'
import { releases } from './changes'

const version = (id: string, day: number, loader: string): ContentVersion => ({
  id,
  project: 'p',
  name: id,
  number: id,
  channel: 'release',
  games: [],
  loaders: [loader],
  published: new Date(Date.UTC(2026, 0, day)).toISOString(),
  downloads: 0,
  files: [],
  dependencies: [],
})

test('files of the same release are shown once', () => {
  const list = [version('a', 20, 'fabric'), version('b', 20, 'bukkit'), version('c', 19, 'forge'), version('d', 2, 'fabric')]
  const changes = new Map([
    ['a', 'Fixes'],
    ['b', 'Only here'],
    ['c', 'Fixes'],
    ['d', 'Fixes'],
  ])
  const found = releases(list, changes)
  expect(found.map((one) => [one.version.id, one.others])).toEqual([
    ['a', 1],
    ['b', 0],
    // The same words, but another time.
    ['d', 0],
  ])
  expect(found[0]?.loaders).toEqual(['fabric', 'forge'])
})

test('what has not arrived yet is not shown', () => {
  expect(releases([version('a', 1, 'fabric')], new Map())).toEqual([])
})
