import { reactive } from 'vue'

/** Dialogs that can be opened from anywhere. */
export const dialogs = reactive({
  create: false,
  /** Where the creation dialog grows from. */
  origin: null as HTMLElement | null,
  options: { open: false, id: '' },
  remove: { open: false, id: '' },
  group: { open: false, id: '' },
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
export function openRemove(id: string): void {
  dialogs.remove = { open: true, id }
}
