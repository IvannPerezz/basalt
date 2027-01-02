import { expect, test } from 'vitest'

import type { OtherInstances, OtherLauncher } from '../ipc/bindings'
import { sourcesOf } from './others'

const one = (launcher: OtherLauncher, folder: string): OtherInstances => ({ launcher, folder, items: [] })

test('the usual launchers are always offered, and the others only if they are shown', () => {
  const found = [one('official', 'm'), one('prism', 'p'), one('prism', 'multimc')]
  const seen = (all: boolean) => sourcesOf(found, () => all).map((source) => [source.launcher, source.found?.folder])
  const usual = [['modrinth_app', undefined], ['prism', 'p'], ['prism', 'multimc'], ['curse_forge', undefined]]
  expect(seen(false)).toEqual(usual)
  expect(seen(true)).toEqual([...usual, ['official', 'm']])
})
