import type { Look, NewLook, SavedSkin, SkinVariant } from '../ipc/bindings'

export interface Outfit {
  texture: string
  variant: SkinVariant
}
export const same = (a?: Outfit, b?: Outfit) => a?.texture === b?.texture && a?.variant === b?.variant

/** What an account will look like if a change is accepted. */
export function dressed(look: Look, change: NewLook): Look {
  if (change.type === 'skin') return { ...look, skin: change.texture, variant: change.variant }
  if (change.type === 'cape') return { ...look, capes: look.capes.map((cape) => ({ ...cape, active: cape.id === change.id })) }
  // Only the services know which one they give.
  return look
}

/** 'all', 'game', or a group with 'in:' before its name. */
export type Shelf = 'all' | 'game' | `in:${string}`

/** Groups that have a skin, by their name. */
export const groupsOf = (skins: readonly SavedSkin[]): string[] =>
  [...new Set(skins.flatMap(({ group }) => group ?? []))].sort((a, b) => a.localeCompare(b))

export function onShelf(skins: readonly SavedSkin[], shelf: Shelf, search: string): SavedSkin[] {
  const text = search.trim().toLocaleLowerCase()
  return skins.filter(
    (skin) =>
      (shelf === 'all' || (skin.group && shelf === `in:${skin.group}`)) &&
      skin.name.toLocaleLowerCase().includes(text),
  )
}
