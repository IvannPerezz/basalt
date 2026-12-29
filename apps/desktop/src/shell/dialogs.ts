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
export function openRemove(id: string): void {
  dialogs.remove = { open: true, id }
}
