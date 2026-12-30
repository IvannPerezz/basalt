import { describe, expect, it } from 'vitest'

import type { ContentVersion } from '../ipc/bindings'
import { isLoader, kindOf, modLoaders, works } from './kinds'
import { filters, toQuery } from './search'

const quilt = { game: '26.4.1', loader: { kind: 'quilt', version: '1' } } as const

describe('search', () => {
  it('takes the game and the loader from the instance', () => {
    const chosen = { ...filters, text: ' sodium ', page: 2, games: ['1.8.9', '1.8.8'], loaders: ['forge'] }
    expect(toQuery('mod', chosen)).toMatchObject({ text: 'sodium', offset: 40, games: ['1.8.9', '1.8.8'], loaders: ['forge'] })
    expect(toQuery('mod', chosen, quilt)).toMatchObject({ games: ['26.4.1'], loaders: ['quilt', 'fabric'] })
  })

  it('only asks for what each source understands', () => {
    const chosen = { ...filters, loaders: ['forge'], categories: ['magic'], clientOnly: true, openSource: true }
    expect(toQuery('mod', chosen, undefined, 'curseforge')).toMatchObject({
      loaders: [],
      categories: ['magic'],
      client_only: false,
      open_source: false,
    })
    expect(toQuery('mod', { ...chosen, games: ['1.20.1'] }, undefined, 'both')).toMatchObject({
      loaders: ['forge'],
      categories: [],
    })
  })
})

describe('kinds', () => {
  const version = (games: string[], loaders: string[]) => ({ games, loaders }) as ContentVersion

  it('knows what works in an instance', () => {
    expect(works(version(['26.4.1'], ['fabric']), 'mod', quilt)).toBe(true)
    expect(works(version(['26.4.1'], ['forge']), 'mod', quilt)).toBe(false)
    expect(works(version(['26.4'], ['minecraft']), 'resourcepack', quilt)).toBe(false)
    expect(works(version(['26.4.1'], ['iris']), 'shader', quilt)).toBe(true)
    expect(works(version(['26.4.1'], ['fabric']), 'mod', { game: '26.4.1' })).toBe(false)
    expect(modLoaders({ game: '1.20.1', loader: { kind: 'neoforge', version: '1' } })).toEqual(['neoforge', 'forge'])
  })

  it('tells loaders from categories', () => {
    const names = ['neoforge', 'legacy-fabric', 'iris', 'vanilla', 'vanilla-like', 'utility', 'minecraft']
    expect(names.filter((name) => !isLoader(name))).toEqual(['vanilla-like', 'utility'])
  })

  it('tells what each version is', () => {
    expect(kindOf(['datapack'], ['mod', 'datapack'])).toBe('datapack')
    expect(kindOf(['datapack', 'fabric'], ['mod'])).toBe('mod')
    expect(kindOf(['paper'], ['mod', 'plugin'])).toBeUndefined()
  })
})
