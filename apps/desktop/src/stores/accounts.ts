import { defineStore } from 'pinia'
import { computed, reactive, ref } from 'vue'

import { report } from '../errors'
import { commands, type Account } from '../ipc/bindings'

export const useAccounts = defineStore('accounts', () => {
  const list = ref<Account[]>([])
  const loaded = ref(false)
  /** Pictures of the faces, by account. */
  const faces = reactive(new Map<string, string>())
  const signingIn = ref(false)
  /** The dialog starts with a code, not with the browser. */
  const byCode = ref(false)
  let afterwards: (() => void) | undefined

  const active = computed(() => list.value.find((account) => account.active))

  async function face(id: string): Promise<void> {
    try {
      faces.set(id, await commands.accountFace(id))
    } catch (error) {
      // There is an icon in its place.
      console.warn(error)
    }
  }

  async function load(): Promise<void> {
    try {
      list.value = await commands.accounts()
      loaded.value = true
      await Promise.all(list.value.map(({ id }) => face(id)))
    } catch (error) {
      console.error(error)
    }
  }

  async function use(id: string): Promise<void> {
    try {
      await commands.useAccount(id)
      await load()
    } catch (error) {
      report(error)
    }
  }

  async function remove(id: string): Promise<void> {
    try {
      await commands.removeAccount(id)
      faces.delete(id)
      await load()
    } catch (error) {
      report(error)
    }
  }

  /** Opens the sign-in dialog. `then` runs only if it ends well. */
  function askToSignIn(then?: () => void, code = false): void {
    afterwards = then
    byCode.value = code
    signingIn.value = true
  }

  async function signedIn(): Promise<void> {
    signingIn.value = false
    const next = afterwards
    afterwards = undefined
    await load()
    next?.()
  }

  return { list, loaded, faces, active, signingIn, byCode, load, use, remove, askToSignIn, signedIn }
})
