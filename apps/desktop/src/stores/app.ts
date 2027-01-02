import { defineStore } from 'pinia'
import { ref } from 'vue'

import { errorCode, report } from '../errors'
import { commands, type AppInfo, type AppUpdate, type Settings } from '../ipc/bindings'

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

  /** A new version of the app. */
  const update = ref<AppUpdate | null>(null)
  /** While a notice tells it. Later it waits in the side bar. */
  const announcing = ref(false)
  async function lookForUpdate(): Promise<void> {
    update.value = await commands.findUpdate()
  }
  /** Without being asked for, so its errors are not shown. */
  async function lookQuietly(): Promise<boolean> {
    if (!info.value?.updates) return false
    try {
      await lookForUpdate()
    } catch (error) {
      console.warn(errorCode(error))
    }
    return Boolean(update.value)
  }

  return { info, settings, online, load, change, update, announcing, lookForUpdate, lookQuietly }
})
