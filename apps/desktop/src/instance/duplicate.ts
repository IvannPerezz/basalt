import { report } from '../errors'
import { i18n } from '../i18n'
import { commands, type InstanceView } from '../ipc/bindings'
import { notify } from '../ui/toasts'

/** Copies an instance with its worlds and files. */
export async function duplicate({ id, name }: Pick<InstanceView, 'id' | 'name'>): Promise<boolean> {
  const { t } = i18n.global
  try {
    const copy = await commands.duplicateInstance(id, t('instance.copy_name', { name }))
    notify('success', t('instance.duplicated', { name: copy.name }))
    return true
  } catch (error) {
    report(error)
    return false
  }
}
