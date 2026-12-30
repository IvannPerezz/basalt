import type { GameVersion } from '../ipc/bindings'

/**
 * Some projects work with a hundred versions of the game, so those of one family go together:
 * 1.21, 1.21.1 and 1.21.4 are "1.21.x". `known` is the list of Mojang, which gives the order. What is
 * not a release only counts if there is nothing else.
 */
export function gameFamilies(games: readonly string[], known: readonly GameVersion[]): string[] {
  const own = new Set(games)
  const mine = known.filter(({ id }) => own.has(id))
  const releases = mine.filter(({ kind }) => kind === 'release')
  // Without the list, or with names that are not of Mojang, they stay as the source gives them.
  if (!releases.length) return (mine.length ? mine.map(({ id }) => id) : [...games]).slice(0, 12)
  const families = new Map<string, string[]>()
  for (const { id } of releases) {
    const family = /^\d+\.\d+(?=\.\d+$|$)/.exec(id)?.[0] ?? id
    families.set(family, [...(families.get(family) ?? []), id])
  }
  return [...families].map(([family, ids]) => (ids.length > 1 ? `${family}.x` : (ids[0] ?? family)))
}
