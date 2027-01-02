import { expect, test } from 'vitest'

import type { Look, SavedSkin } from '../ipc/bindings'
import { dressed, groupsOf, onShelf } from './wardrobe'

const skin = (id: number, name: string, more: Partial<SavedSkin> = {}): SavedSkin => ({
  id,
  name,
  variant: 'classic',
  texture: name,
  ...more,
})
const skins = [skin(1, 'Knight', { group: 'PvP' }), skin(2, 'Forest', { group: 'Events' }), skin(3, 'Night')]
const names = (list: SavedSkin[]) => list.map(({ name }) => name)

test('a change is seen before it is accepted', () => {
  const cape = (id: string, active: boolean) => ({ id, active, name: id, texture: null })
  const look: Look = { skin: 'a', variant: 'classic', capes: [cape('1', true), cape('2', false)] }
  const active = (one: Look) => one.capes.filter((each) => each.active).map(({ id }) => id)
  expect(active(dressed(look, { type: 'cape', id: '2' }))).toEqual(['2'])
  expect(active(dressed(look, { type: 'cape', id: null }))).toEqual([])
  const other = dressed(look, { type: 'skin', texture: 'b', variant: 'slim' })
  expect([other.skin, other.variant, active(other)]).toEqual(['b', 'slim', ['1']])
  expect(dressed(look, { type: 'default_skin' })).toEqual(look)
})

test('each shelf has its skins', () => {
  expect(names(onShelf(skins, 'all', ''))).toEqual(['Knight', 'Forest', 'Night'])
  expect(names(onShelf(skins, 'in:Events', ''))).toEqual(['Forest'])
  expect(names(onShelf(skins, 'game', ''))).toEqual([])
  expect(names(onShelf(skins, 'all', ' NIGH'))).toEqual(['Knight', 'Night'])
  expect(groupsOf(skins)).toEqual(['Events', 'PvP'])
})
