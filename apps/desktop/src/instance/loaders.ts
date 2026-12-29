import type { InstanceView, Loader, LoaderVersion } from '../ipc/bindings'

/** Names of products: they are not translated. */
export const loaderNames: Record<Loader | 'vanilla', string> = {
  vanilla: 'Vanilla',
  fabric: 'Fabric',
  forge: 'Forge',
  neoforge: 'NeoForge',
  quilt: 'Quilt',
}
export type LoaderChoice = keyof typeof loaderNames

export function describe({ loader, game }: InstanceView): string {
  return `${loaderNames[loader?.kind ?? 'vanilla']} ${game}`
}

/** Same choice as `preselected` in `crates/loaders`. */
export function preselected(versions: readonly LoaderVersion[]): LoaderVersion | undefined {
  const usable = versions.filter((version) => !version.unavailable)
  return (
    usable.find((version) => version.recommended) ??
    usable.find((version) => version.channel === 'stable') ??
    usable[0]
  )
}
