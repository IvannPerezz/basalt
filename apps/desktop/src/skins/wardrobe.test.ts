import { expect, test } from 'vitest'

import type { SavedSkin } from '../ipc/bindings'
import { capeFor, groupsOf, onShelf } from './wardrobe'

const skin = (id: number, name: string, more: Partial<SavedSkin> = {}): SavedSkin => ({
  id,
  name,
  variant: 'classic',
  texture: name,
  favorite: false,
  cape: { type: 'keep' },
  ...more,
})
const skins = [skin(1, 'Knight', { favorite: true, group: 'PvP' }), skin(2, 'Forest', { group: 'Events' }), skin(3, 'Night')]
const names = (list: SavedSkin[]) => list.map(({ name }) => name)

test('each shelf has its skins', () => {
  expect(names(onShelf(skins, 'all', ''))).toEqual(['Knight', 'Forest', 'Night'])
  expect(names(onShelf(skins, 'favorites', ''))).toEqual(['Knight'])
  expect(names(onShelf(skins, 'in:Events', ''))).toEqual(['Forest'])
  expect(names(onShelf(skins, 'game', ''))).toEqual([])
  expect(names(onShelf(skins, 'all', ' NIGH'))).toEqual(['Knight', 'Night'])
  expect(groupsOf(skins)).toEqual(['Events', 'PvP'])
})

test('a cape that the account does not have is not asked for', () => {
  const capes = [{ id: 'a' }]
  expect(capeFor({ type: 'keep' }, capes)).toBeUndefined()
  expect(capeFor({ type: 'none' }, capes)).toBeNull()
  expect(capeFor({ type: 'wear', id: 'a' }, capes)).toBe('a')
  expect(capeFor({ type: 'wear', id: 'b' }, capes)).toBeUndefined()
})
