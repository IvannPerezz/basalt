import { defineStore } from 'pinia'
import { reactive, watch } from 'vue'

import { errorCode, report } from '../errors'
import { i18n } from '../i18n'
import { commands, type ContentList, type InstallPlan } from '../ipc/bindings'
import { downloadByHand } from '../shell/dialogs'
import { notify } from '../ui/toasts'
import { useInstances } from './instances'

/** Mods, packs and shaders of the instances that were opened. */
export const useContent = defineStore('content', () => {
  const lists = reactive(new Map<string, ContentList>())
  const { t } = i18n.global

  /** Reads the folders, and then finds out what the unknown files are. */
  async function load(id: string): Promise<void> {
    const list = await commands.content(id)
    lists.set(id, list)
    if (!list.unknown) return
    try {
      lists.set(id, await commands.identifyContent(id))
    } catch (error) {
      // Without connection they keep the name of their file.
      console.warn(errorCode(error))
    }
  }

  /** Runs a change and shows its result or its error. Returns whether it worked. */
  async function change(id: string, action: Promise<ContentList>): Promise<boolean> {
    try {
      lists.set(id, await action)
      return true
    } catch (error) {
      report(error)
      return false
    }
  }

  const installed = (id: string, project: string) =>
    lists.get(id)?.items.find((item) => item.project === project)

  async function undo(id: string): Promise<void> {
    const kind = lists.get(id)?.last?.kind
    /** The version of the game may have changed with it. */
    const deep = kind === 'game' || kind === 'pack'
    const instances = useInstances()
    const free = () => !instances.byId(id)?.activity
    // The new version may still be downloading, and it is no longer wanted.
    if (deep && instances.byId(id)?.activity?.type === 'installing') {
      await instances.stop(id)
      if (!free()) await new Promise<void>((done) => watch(free, () => done(), { once: true }))
    }
    if (!(await change(id, commands.undoContent(id)))) return
    notify('success', t('content.undone'))
    // The files of the previous version may no longer be there.
    if (deep) void instances.install(id)
  }

  function done(id: string, text: string): void {
    notify('success', text, { label: t('content.undo'), run: () => void undo(id) })
  }

  /** Installs what a plan said. */
  async function install(id: string, plan: InstallPlan, world: string | null, text: string): Promise<boolean> {
    const byHand = plan.items.filter((item) => item.manual).map((item) => item.version)
    if (!(await downloadByHand(byHand))) return false
    const chosen = plan.items.map(({ kind, version, needed_by }) => ({
      kind,
      version,
      needed: Boolean(needed_by),
    }))
    const worked = await change(id, commands.installContent(id, chosen, world))
    if (worked) done(id, text)
    return worked
  }

  return { lists, load, change, installed, undo, done, install }
})
