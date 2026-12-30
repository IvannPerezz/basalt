import { describe, expect, it } from 'vitest'

import { filters, toQuery } from '../content/search'
import { describeServer, runs } from './software'

const paper = { software: 'paper', game: '1.21.4' } as const
const proxy = { software: 'velocity' } as const

describe('servers', () => {
  it('know which plugins they run', () => {
    expect(runs({ games: ['1.21.4'], loaders: ['bukkit'] }, paper)).toBe(true)
    expect(runs({ games: ['1.21.4'], loaders: ['folia', 'purpur'] }, paper)).toBe(false)
    expect(runs({ games: ['1.20'], loaders: ['paper'] }, paper)).toBe(false)
    expect(runs({ games: ['1.20'], loaders: ['velocity'] }, proxy)).toBe(true)
    expect([describeServer(paper), describeServer(proxy)]).toEqual(['Paper 1.21.4', 'Velocity'])
  })

  it('limit the search', () => {
    const chosen = { ...filters, games: ['1.8.9'], loaders: ['folia'] }
    const loaders = ['paper', 'spigot', 'bukkit']
    expect(toQuery('plugin', chosen, undefined, 'modrinth', paper)).toMatchObject({ games: ['1.21.4'], loaders })
    expect(toQuery('plugin', chosen, undefined, 'modrinth', proxy)).toMatchObject({ games: [], loaders: ['velocity'] })
    expect(toQuery('plugin', chosen)).toMatchObject({ games: ['1.8.9'], loaders: ['folia'] })
  })
})
