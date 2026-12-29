import { expect, it } from 'vitest'

import type { ContentItem } from '../ipc/bindings'
import { arrange, pick } from './list'

const item = (title: string, more: Partial<ContentItem> = {}): ContentItem => ({
  path: title,
  file: `${title}.jar`,
  kind: 'mod',
  title,
  enabled: true,
  locked: false,
  from_pack: false,
  size: 1,
  modified: 1,
  ...more,
})
const titles = (items: ContentItem[]) => items.map(({ title }) => title)

it('searches, filters and orders', () => {
  const items = [item('sodium', { size: 9 }), item('Iris', { enabled: false }), item('Lithium', { modified: 5 })]
  expect(titles(arrange(items, '', 'all', 'name'))).toEqual(['Iris', 'Lithium', 'sodium'])
  expect(titles(arrange(items, '', 'all', 'size'))[0]).toBe('sodium')
  expect(titles(arrange(items, '', 'all', 'recent'))[0]).toBe('Lithium')
  expect(titles(arrange(items, 'IUM.jar', 'on', 'name'))).toEqual(['Lithium', 'sodium'])
  expect(titles(arrange(items, '', 'off', 'name'))).toEqual(['Iris'])
})

it('chooses rows like a folder', () => {
  const paths = ['a', 'b', 'c', 'd']
  const chosen = (...args: Parameters<typeof pick>) => [...pick(...args)].sort().join('')
  expect(chosen(new Set(['d']), paths, 'b', '', false, false)).toBe('b')
  expect(chosen(new Set(['b']), paths, 'b', 'b', false, false)).toBe('')
  expect(chosen(new Set(['b']), paths, 'd', 'b', true, false)).toBe('bcd')
  expect(chosen(new Set(['d']), paths, 'a', 'b', true, true)).toBe('abd')
  expect(chosen(new Set(['a', 'b']), paths, 'b', 'a', false, true)).toBe('a')
})
