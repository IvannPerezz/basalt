import type { SavedSkin, SkinVariant } from '../ipc/bindings'

export interface Outfit {
  texture: string
  variant: SkinVariant
}
export const same = (a?: Outfit, b?: Outfit) => a?.texture === b?.texture && a?.variant === b?.variant

/** 'all', 'favorites', 'game', or a group with 'in:' before its name. */
export type Shelf = 'all' | 'favorites' | 'game' | `in:${string}`

/** Groups that have a skin, by their name. */
export const groupsOf = (skins: readonly SavedSkin[]): string[] =>
  [...new Set(skins.flatMap(({ group }) => group ?? []))].sort((a, b) => a.localeCompare(b))

export function onShelf(skins: readonly SavedSkin[], shelf: Shelf, search: string): SavedSkin[] {
  const text = search.trim().toLocaleLowerCase()
  return skins.filter(
    (skin) =>
      (shelf === 'all' || (shelf === 'favorites' ? skin.favorite : shelf === `in:${skin.group ?? ''}` && skin.group)) &&
      skin.name.toLocaleLowerCase().includes(text),
  )
}
