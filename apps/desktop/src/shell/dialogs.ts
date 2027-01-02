import { reactive } from 'vue'

import type { Kind } from '../content/kinds'
import type { ProjectRef } from '../ipc/bindings'

export interface ToInstall {
  project: ProjectRef
  /** More than one if the project is several things. */
  kinds: Kind[]
  version?: string
  instance?: string | undefined
  world?: string
}

/** A modpack, from a source or from a file. Without an instance it creates one. */
export interface ToOpen {
  project?: ProjectRef
  /** The newest one if it is not said. */
  version?: string
  file?: string
  instance?: string
}

export interface ToServer {
  project: ProjectRef
  /** The newest one if it is not said. */
  version?: string
  server?: string | undefined
}

export type OptionsSection = 'general' | 'installation' | 'window' | 'java' | 'hooks'

export type SettingsSection =
  | 'appearance'
  | 'behavior'
  | 'language'
  | 'accounts'
  | 'curseforge'
  | 'java'
  | 'window'
  | 'hooks'
  | 'sync'
  | 'resources'
  | 'trouble'
  | 'about'

/** Dialogs that can be opened from anywhere. */
export const dialogs = reactive({
  create: false,
  import: false,
  /** Where those two grow from. */
  origin: null as HTMLElement | null,
  options: { open: false, id: '', section: 'general' as OptionsSection },
  settings: { open: false, section: 'appearance' as SettingsSection, origin: null as HTMLElement | null },
  remove: { open: false, id: '' },
  group: { open: false, id: '' },
  game: { open: false, id: '' },
  install: { open: false, project: { id: '', title: '' }, kinds: [] } as ToInstall & { open: boolean },
  plugin: { open: false, project: { id: '', title: '' } } as ToServer & { open: boolean },
  /** Without an identifier it registers a new one. */
  server: { open: false, id: '' } as { open: boolean; id: string; done?: (id: string) => void },
  pack: { open: false } as ToOpen & { open: boolean },
  export: { open: false, id: '' },
  manual: { open: false, versions: [] as string[], done: (() => undefined) as (worked: boolean) => void },
})

export function openCreate(event?: Event): void {
  dialogs.origin = (event?.currentTarget as HTMLElement | null | undefined) ?? null
  dialogs.create = true
}
export function openImport(event: Event): void {
  dialogs.origin = event.currentTarget as HTMLElement | null
  dialogs.import = true
}
export function openOptions(id: string, section: OptionsSection = 'general'): void {
  dialogs.options = { open: true, id, section }
}
/** Without a section, the last one that was seen. */
export function openSettings(section?: SettingsSection, event?: Event): void {
  dialogs.settings = {
    open: true,
    section: section ?? dialogs.settings.section,
    origin: (event?.currentTarget as HTMLElement | null | undefined) ?? null,
  }
}
export function openNewGroup(id: string): void {
  dialogs.group = { open: true, id }
}
export function openGame(id: string): void {
  dialogs.game = { open: true, id }
}
export function openInstall(what: ToInstall): void {
  dialogs.install = { ...what, open: true }
}
export function openPlugin(what: ToServer): void {
  dialogs.plugin = { ...what, open: true }
}
export function openServer(id: string, done?: (id: string) => void): void {
  dialogs.server = { open: true, id, ...(done && { done }) }
}
export function openPack(what: ToOpen): void {
  dialogs.pack = { ...what, open: true }
}
export function openExport(id: string): void {
  dialogs.export = { open: true, id }
}
/** Asks for files that only the user can download. Resolves to whether they are all here. */
export function downloadByHand(versions: string[]): Promise<boolean> {
  if (!versions.length) return Promise.resolve(true)
  return new Promise((done) => (dialogs.manual = { open: true, versions, done }))
}
export function openRemove(id: string): void {
  dialogs.remove = { open: true, id }
}
