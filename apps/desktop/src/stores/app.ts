import { defineStore } from 'pinia'
import { ref } from 'vue'

import { report } from '../errors'
import { commands, type AppInfo, type Settings } from '../ipc/bindings'

/** What never changes, and the general settings. */
export const useApp = defineStore('app', () => {
  const info = ref<AppInfo>()
  const settings = ref<Settings>()
  const online = ref(navigator.onLine)
  addEventListener('online', () => (online.value = true))
  addEventListener('offline', () => (online.value = false))

  async function load(): Promise<void> {
    try {
      info.value = await commands.appInfo()
      settings.value = await commands.settings()
    } catch (error) {
      console.error(error)
    }
  }

  /** Changes part of the settings. If they are not valid, the previous ones stay. */
  async function change(part: Partial<Settings>): Promise<void> {
    if (!settings.value) return
    const next = { ...settings.value, ...part }
    try {
      await commands.saveSettings(next)
      settings.value = next
    } catch (error) {
      report(error)
      // A new object, so the fields show the saved value again.
      settings.value = { ...settings.value }
    }
  }

  return { info, settings, online, load, change }
})
