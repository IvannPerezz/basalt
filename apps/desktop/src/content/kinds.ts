import { Blocks, Database, Image, Sun } from '@lucide/vue'

import type { ContentVersion, InstanceView, ProjectKind } from '../ipc/bindings'
import { isSoftware, SOFTWARE } from '../servers/software'

/** What an instance can have. Modpacks and plugins of servers are not here. */
export const KINDS = ['mod', 'resourcepack', 'datapack', 'shader'] as const satisfies readonly ProjectKind[]
export type Kind = (typeof KINDS)[number]

/** What can be looked for. A modpack is not inside an instance: it is one. Plugins are for servers. */
export const SHELVES = ['mod', 'modpack', 'resourcepack', 'datapack', 'shader', 'plugin'] as const satisfies readonly ProjectKind[]
export type Shelf = (typeof SHELVES)[number]
export const isShelf = (kind: unknown): kind is Shelf => SHELVES.some((one) => one === kind)

export const kindIcons = { mod: Blocks, resourcepack: Image, datapack: Database, shader: Sun }

export const isKind = (kind: unknown): kind is Kind => KINDS.some((one) => one === kind)

/** Loaders that can be chosen when looking for each kind. */
export const loadersOf: Record<Shelf, readonly string[]> = {
  mod: ['fabric', 'forge', 'neoforge', 'quilt'],
  modpack: ['fabric', 'forge', 'neoforge', 'quilt'],
  resourcepack: [],
  datapack: [],
  shader: ['iris', 'optifine'],
  plugin: SOFTWARE,
}
/** Searches answer with loaders among the categories. */
export const isLoader = (name: string) =>
  /^(?:minecraft|datapack|modloader|rift|java-agent|ornithe|nilloader|geyser)$|fabric|forge|babric|quilt|liteloader/.test(name) ||
  SHADERS.includes(name) ||
  isSoftware(name)
const SHADERS = ['iris', 'optifine', 'canvas', 'vanilla']

type Target = Pick<InstanceView, 'game' | 'loader'>

/** Loaders whose mods work in an instance. Same rule as `ProjectKind::loaders` in `crates/content`. */
export function modLoaders({ game, loader }: Target): string[] {
  if (loader?.kind === 'quilt') return ['quilt', 'fabric']
  if (loader?.kind === 'neoforge' && game === '1.20.1') return ['neoforge', 'forge']
  return loader ? [loader.kind] : []
}

/** What a version is in an instance, by its loaders. Nothing if it is a plugin. */
export function kindOf(loaders: readonly string[], known: readonly ProjectKind[]): Kind | undefined {
  if (loaders.some((loader) => loadersOf.mod.includes(loader))) return 'mod'
  if (loaders.includes('minecraft')) return 'resourcepack'
  if (loaders.includes('datapack')) return 'datapack'
  if (loaders.some((loader) => SHADERS.includes(loader))) return 'shader'
  if (loaders.some(isSoftware)) return undefined
  return known.includes('mod') ? 'mod' : undefined
}

export function works(version: ContentVersion, kind: Kind | undefined, target: Target): boolean {
  if (!kind || !version.games.includes(target.game)) return false
  return kind !== 'mod' || modLoaders(target).some((loader) => version.loaders.includes(loader))
}
