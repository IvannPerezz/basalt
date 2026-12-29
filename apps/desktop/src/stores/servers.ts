import { defineStore } from 'pinia'
import { reactive, ref } from 'vue'

import { errorCode, report } from '../errors'
import { i18n } from '../i18n'
import { commands, type ContentList, type InstallPlan, type PluginServer, type ServerForm } from '../ipc/bindings'
import { downloadByHand } from '../shell/dialogs'
import { notify } from '../ui/toasts'

/** Folders of servers that the user registered, and their plugins. */
export const useServers = defineStore('servers', () => {
  const list = ref<PluginServer[]>([])
  const loaded = ref(false)
  const failure = ref<unknown>()
  const plugins = reactive(new Map<string, ContentList>())
  /** Servers whose plugins are changing. */
  const busy = reactive(new Set<string>())
  const { t } = i18n.global

  const byId = (id: string) => list.value.find((server) => server.id === id)

  async function load(): Promise<void> {
    try {
      list.value = await commands.pluginServers()
      failure.value = undefined
      loaded.value = true
    } catch (error) {
      failure.value = error
    }
  }

  async function save(id: string | null, form: ServerForm): Promise<PluginServer> {
    const server = await commands.savePluginServer(id, form)
    plugins.delete(server.id)
    await load()
    return server
  }

  async function forget(id: string): Promise<boolean> {
    try {
      await commands.forgetPluginServer(id)
    } catch (error) {
      report(error)
      return false
    }
    plugins.delete(id)
    await load()
    return true
  }

  /** Reads the folder, and then finds out what the unknown files are. */
  async function read(id: string): Promise<void> {
    const now = await commands.plugins(id)
    plugins.set(id, now)
    if (!now.unknown) return
    try {
      plugins.set(id, await commands.identifyPlugins(id))
    } catch (error) {
      // Without connection they keep the name of their file.
      console.warn(errorCode(error))
    }
  }

  /** Runs a change and shows its result or its error. Returns whether it worked. */
  async function change(id: string, action: () => Promise<ContentList>): Promise<boolean> {
    if (busy.has(id)) return false
    busy.add(id)
    try {
      const now = await action()
      plugins.set(id, now)
      if (now.unknown) void read(id).catch(console.warn)
      return true
    } catch (error) {
      report(error)
      return false
    } finally {
      busy.delete(id)
    }
  }

  const installed = (id: string, project: string) =>
    plugins.get(id)?.items.find((item) => item.project === project)

  async function undo(id: string): Promise<void> {
    if (await change(id, () => commands.undoPlugins(id))) notify('success', t('content.undone'))
  }
  function done(id: string, text: string): void {
    notify('success', text, { label: t('content.undo'), run: () => void undo(id) })
  }

  /** Installs what a plan said. */
  async function install(id: string, plan: InstallPlan, text: string): Promise<boolean> {
    const byHand = plan.items.filter((item) => item.manual).map((item) => item.version)
    if (!(await downloadByHand(byHand))) return false
    const chosen = plan.items.map(({ kind, version, needed_by }) => ({ kind, version, needed: Boolean(needed_by) }))
    const worked = await change(id, () => commands.installPlugins(id, chosen))
    if (worked) done(id, text)
    return worked
  }

  return { list, loaded, failure, plugins, busy, byId, load, save, forget, read, change, installed, undo, done, install }
})
