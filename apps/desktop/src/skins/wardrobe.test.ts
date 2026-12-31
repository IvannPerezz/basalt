import { expect, test } from 'vitest'

import type { SavedSkin } from '../ipc/bindings'
import { groupsOf, onShelf } from './wardrobe'

const skin = (id: number, name: string, more: Partial<SavedSkin> = {}): SavedSkin => ({
  id,
  name,
  variant: 'classic',
  texture: name,
  favorite: false,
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
