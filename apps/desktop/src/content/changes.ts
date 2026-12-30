import type { ContentVersion } from '../ipc/bindings'

export interface Release {
  /** The newest file is the one that gives the name. */
  version: ContentVersion
  loaders: string[]
  others: number
  html: string
}

const NEAR = 3 * 86_400_000

/**
 * Many authors upload one file for each loader and game with the same text. They are one release if
 * they say the same and were published almost together.
 */
export function releases(versions: readonly ContentVersion[], changes: ReadonlyMap<string, string>): Release[] {
  const all: Release[] = []
  for (const version of versions) {
    const html = changes.get(version.id)
    if (html === undefined) continue
    const same = all.find(
      (one) =>
        one.html === html && Math.abs(Date.parse(one.version.published) - Date.parse(version.published)) < NEAR,
    )
    if (same) {
      same.others++
      same.loaders = [...new Set([...same.loaders, ...version.loaders])]
    } else all.push({ version, loaders: [...version.loaders], others: 0, html })
  }
  return all
}
