import { getCurrentWebview } from '@tauri-apps/api/webview'

import { commands, events } from '../ipc/bindings'
import { router } from '../router'
import { openPack } from './dialogs'

export const isPack = (path: string) => /\.mrpack$/i.test(path)

/** What the system asked to open. It is only shown: installing it is up to the user. */
async function open(): Promise<void> {
  const it = await commands.takeOpening()
  if (it?.type === 'pack') openPack({ file: it.value })
  if (it?.type === 'project') {
    await router.push({ name: 'project', params: { source: 'modrinth', id: it.value } })
  }
}

/** Modpacks dropped anywhere on the window, and files and links opened from outside. */
export async function listenToOpenings(): Promise<void> {
  await getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type !== 'drop') return
    const file = payload.paths.find(isPack)
    if (file) openPack({ file })
  })
  await events.openingArrived.listen(() => void open())
  await open()
}
