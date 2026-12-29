import type { ContentVersion, PluginServer, Software } from '../ipc/bindings'

/** Names of products: they are not translated. The most used ones are first. */
export const softwareNames: Record<Software, string> = {
  paper: 'Paper',
  purpur: 'Purpur',
  folia: 'Folia',
  spigot: 'Spigot',
  bukkit: 'Bukkit',
  sponge: 'Sponge',
  velocity: 'Velocity',
  waterfall: 'Waterfall',
  bungeecord: 'BungeeCord',
}
export const SOFTWARE = Object.keys(softwareNames) as Software[]
export const isSoftware = (name: string): name is Software => name in softwareNames

/** Players of any version go through a proxy, so its plugins are not for one of them. */
export const isProxy = (software: Software) => ['velocity', 'waterfall', 'bungeecord'].includes(software)

const alsoRuns: Partial<Record<Software, Software[]>> = {
  purpur: ['paper', 'spigot', 'bukkit'],
  paper: ['spigot', 'bukkit'],
  spigot: ['bukkit'],
  waterfall: ['bungeecord'],
}
type Target = Pick<PluginServer, 'software' | 'game'>

/** Software whose plugins work in a server. Same rule as `ProjectKind::loaders` in `crates/content`. */
export const pluginLoaders = ({ software }: Target): Software[] => [software, ...(alsoRuns[software] ?? [])]

export const runs = (version: Pick<ContentVersion, 'games' | 'loaders'>, server: Target) =>
  (!server.game || version.games.includes(server.game)) &&
  pluginLoaders(server).some((name) => version.loaders.includes(name))

export const describeServer = ({ software, game }: Target) =>
  [softwareNames[software], game].filter(Boolean).join(' ')
