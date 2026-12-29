import { afterEach, expect, test } from 'vitest'

import { draftKey, drafts, giveShape, join, moveDrafts, parent, takeShape } from './files'

afterEach(() => drafts.clear())

test('a text keeps its line endings and its mark after editing it', () => {
  for (const raw of ['a\nb\n', 'a\r\nb', '\uFEFFa\r\n', '', 'no end']) {
    const { text, ...shape } = takeShape(raw)
    expect(text).not.toMatch(/\r|\uFEFF/)
    expect(giveShape(text, shape)).toBe(raw)
  }
})

test('paths go in and out of folders', () => {
  expect(join('', 'a')).toBe('a')
  expect(join('a/b', 'c')).toBe('a/b/c')
  expect(parent('a/b/c')).toBe('a/b')
  expect(parent('a')).toBe('')
})

test('drafts follow the folder that changes its name', () => {
  const draft = { before: 'a', text: 'b' }
  drafts.set(draftKey('one', 'config/a.toml'), draft)
  drafts.set(draftKey('one', 'config-old/a.toml'), draft)
  moveDrafts('one', 'config', 'settings')
  expect([...drafts.keys()].sort()).toEqual(['one/config-old/a.toml', 'one/settings/a.toml'])
  moveDrafts('one', 'settings')
  expect([...drafts.keys()]).toEqual(['one/config-old/a.toml'])
})
