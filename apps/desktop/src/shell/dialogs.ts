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

/** Dialogs that can be opened from anywhere. */
export const dialogs = reactive({
  create: false,
  /** Where the creation dialog grows from. */
  origin: null as HTMLElement | null,
  options: { open: false, id: '' },
  remove: { open: false, id: '' },
  group: { open: false, id: '' },
  game: { open: false, id: '' },
  install: { open: false, project: { id: '', title: '' }, kinds: [] } as ToInstall & { open: boolean },
  pack: { open: false } as ToOpen & { open: boolean },
  export: { open: false, id: '' },
})

export function openCreate(event?: Event): void {
  dialogs.origin = (event?.currentTarget as HTMLElement | null | undefined) ?? null
  dialogs.create = true
}
export function openOptions(id: string): void {
  dialogs.options = { open: true, id }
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
export function openPack(what: ToOpen): void {
  dialogs.pack = { ...what, open: true }
}
export function openExport(id: string): void {
  dialogs.export = { open: true, id }
}
export function openRemove(id: string): void {
  dialogs.remove = { open: true, id }
}
