import { report } from '../errors'
import { i18n } from '../i18n'
import { commands, type PlayTarget } from '../ipc/bindings'
import { notify } from '../ui/toasts'

/** Leaves a shortcut on the desktop that opens an instance, a world or a server. */
export async function createShortcut(id: string, name: string, target: PlayTarget | null = null): Promise<void> {
  try {
    await commands.createShortcut(id, target, name)
    notify('success', i18n.global.t('instance.shortcut_done', { name }))
  } catch (error) {
    report(error)
  }
}
