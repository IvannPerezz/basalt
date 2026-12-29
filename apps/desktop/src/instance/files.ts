import { reactive } from 'vue'

import { commands } from '../ipc/bindings'

/** What an editor would lose: the mark at the beginning and the line endings of Windows. */
export interface TextShape {
  mark: string
  end: string
}
const MARK = '\uFEFF'

export function takeShape(raw: string): TextShape & { text: string } {
  const mark = raw.startsWith(MARK) ? MARK : ''
  const end = raw.includes('\r\n') ? '\r\n' : '\n'
  return { mark, end, text: raw.slice(mark.length).replaceAll('\r\n', '\n') }
}
export const giveShape = (text: string, { mark, end }: TextShape): string =>
  mark + text.replaceAll('\n', end)

export const join = (folder: string, name: string): string => (folder ? `${folder}/${name}` : name)
export const parent = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf('/')))
export const isPicture = (name: string): boolean => name.toLowerCase().endsWith('.png')

/** Changes that were not saved, by instance and path. They wait while the app is open. */
export const drafts = reactive(new Map<string, { before: string; text: string }>())
export const draftKey = (instance: string, path: string): string => `${instance}/${path}`

/** Forgets the drafts of something that was deleted, and moves the ones of what was renamed. */
export function moveDrafts(instance: string, from: string, to?: string): void {
  const old = draftKey(instance, from)
  for (const [key, draft] of [...drafts]) {
    if (key !== old && !key.startsWith(`${old}/`)) continue
    drafts.delete(key)
    if (to !== undefined) drafts.set(draftKey(instance, to) + key.slice(old.length), draft)
  }
}

/** Where the user was in each instance. */
export const places = new Map<string, { folder: string; file: string }>()

/** Small pictures are made one by one, because each one needs its whole file in memory. */
let last: Promise<unknown> = Promise.resolve()
export function smallPicture(instance: string, path: string, wanted: () => boolean): Promise<string> {
  const mine = last.then(() => (wanted() ? commands.readPicture(instance, path, true) : ''))
  last = mine.catch(() => undefined)
  return mine
}
