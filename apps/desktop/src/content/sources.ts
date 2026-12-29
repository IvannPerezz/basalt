import { computed, ref } from 'vue'

import { commands, type CurseForgeKey, type Source } from '../ipc/bindings'
import { remembered } from '../remembered'

/** Which key is used, never the key. Until it is known, only Modrinth is shown. */
export const curseforgeKey = ref<CurseForgeKey>('missing')
export const hasCurseForge = computed(() => curseforgeKey.value !== 'missing')

export const SOURCES = ['modrinth', 'curseforge', 'both'] as const
export type Choice = (typeof SOURCES)[number]
const chosen = remembered<Choice>('discover-source', SOURCES)
/** Where projects are looked for. */
export const source = computed<Choice>({
  get: () => (hasCurseForge.value ? chosen.value : 'modrinth'),
  set: (value) => (chosen.value = value),
})

/** The core writes the source in the identifiers. */
export const sourceOf = (id: string): Source => (id.startsWith('curseforge:') ? 'curseforge' : 'modrinth')

export async function loadKey(): Promise<void> {
  try {
    curseforgeKey.value = await commands.curseforgeKey()
  } catch (error) {
    console.warn(error)
  }
}
