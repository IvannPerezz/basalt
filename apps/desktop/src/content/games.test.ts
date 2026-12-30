import { expect, test } from 'vitest'

import type { GameVersion } from '../ipc/bindings'
import { gameFamilies } from './games'

const known = (['26.4.1', '26.4', '26.4-rc-1', '26.3', '1.21.11', '1.21', '24w14a', '1.8.8', 'b1.7.3'] as const).map(
  (id): GameVersion => ({
    id,
    kind: /rc|w/.test(id) ? 'snapshot' : id.startsWith('b') ? 'old_beta' : 'release',
    release_time: '',
  }),
)

test('versions of the game are joined in families, in the order of Mojang', () => {
  const games = ['1.21', '1.21.11', '1.8.8', '24w14a', '26.3', '26.4', '26.4-rc-1', '26.4.1']
  expect(gameFamilies(games, known)).toEqual(['26.4.x', '26.3', '1.21.x', '1.8.8'])
})

test('without releases, or without the list, nothing is hidden', () => {
  expect(gameFamilies(['24w14a', '26.4-rc-1'], known)).toEqual(['26.4-rc-1', '24w14a'])
  expect(gameFamilies(['1.21'], [])).toEqual(['1.21'])
  expect(gameFamilies([], known)).toEqual([])
})
