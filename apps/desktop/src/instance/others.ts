import { computed, ref } from 'vue'

import { errorCode, errorText } from '../errors'
import { i18n } from '../i18n'
import { commands, type OtherInstance, type OtherInstances, type OtherLauncher } from '../ipc/bindings'
import { notify } from '../ui/toasts'
import { iconFromUrl } from './icon'

/** Names of products. */
export const launcherNames: Record<OtherLauncher, string> = {
  modrinth_app: 'Modrinth App',
  prism: 'Prism Launcher',
  curse_forge: 'CurseForge',
  at_launcher: 'ATLauncher',
  official: 'Minecraft Launcher',
}
/** Always offered, also if they are not found. */
const USUAL: readonly OtherLauncher[] = ['modrinth_app', 'prism', 'curse_forge']
/** More copies at once only make each one slower. */
const AT_ONCE = 3

/** A launcher to choose. Without a folder it was not found. */
export interface Source {
  launcher: OtherLauncher
  found?: OtherInstances
}
export interface Chosen {
  folder: string
  item: OtherInstance
}

/** The usual ones first, each with all its folders. */
export function sourcesOf(found: readonly OtherInstances[], shown: (one: OtherInstances) => boolean): Source[] {
  const usual = USUAL.flatMap((launcher): Source[] => {
    const own = found.filter((one) => one.launcher === launcher)
    return own.length ? own.map((one) => ({ launcher, found: one })) : [{ launcher }]
  })
  const others = found.filter((one) => !USUAL.includes(one.launcher) && shown(one))
  return [...usual, ...others.map((one) => ({ launcher: one.launcher, found: one }))]
}
/** What could run anything on the computer. */
export const riskOf = ({ options: { hooks, jvm_args } }: OtherInstance): string[] =>
  [hooks?.before, hooks?.wrapper, hooks?.after, jvm_args].filter((one): one is string => Boolean(one))

/** Copies several. The library shows each one with its progress. */
async function copy(list: readonly Chosen[], withCommands: boolean): Promise<void> {
  const left = [...list]
  const next = async (): Promise<void> => {
    for (let one = left.shift(); one; one = left.shift()) {
      try {
        await commands.importInstance(one.folder, one.item.id, await iconFromUrl(one.item.icon), withCommands)
      } catch (error) {
        // The others still come.
        if (errorCode(error) !== 'cancelled') notify('error', `${one.item.name}: ${errorText(error)}`)
      }
    }
  }
  await Promise.all(Array.from({ length: AT_ONCE }, next))
}

/** Steps to bring instances of other launchers: from which ones, and which of their instances. */
export function useOthers(all: boolean) {
  const found = ref<OtherInstances[]>()
  const step = ref<'from' | 'which'>('from')
  /** Folders of the launchers that are chosen. */
  const from = ref<string[]>([])
  const chosen = ref<Chosen[]>([])
  const withCommands = ref(false)
  const failure = ref('')
  const byHand = ref<string[]>([])

  const sources = computed(() => sourcesOf(found.value ?? [], ({ folder }) => all || byHand.value.includes(folder)))
  const lists = computed(() => sources.value.flatMap((one) => (one.found && from.value.includes(one.found.folder) ? one.found : [])))
  const risky = computed(() => chosen.value.filter(({ item }) => riskOf(item).length))
  const ready = computed(() => (step.value === 'from' ? from.value.length > 0 : chosen.value.length > 0))

  async function start(): Promise<void> {
    found.value = undefined
    step.value = 'from'
    from.value = []
    chosen.value = []
    withCommands.value = false
    failure.value = ''
    byHand.value = []
    try {
      found.value = await commands.otherLaunchers()
    } catch (error) {
      found.value = []
      failure.value = errorText(error)
    }
    const [only, second] = sources.value.filter((one) => one.found)
    if (only?.found && !second) from.value = [only.found.folder]
  }
  function toggle(folder: string): void {
    from.value = from.value.includes(folder) ? from.value.filter((one) => one !== folder) : [...from.value, folder]
  }
  /** For one that is in another place. */
  async function look(): Promise<void> {
    failure.value = ''
    try {
      const [folder] = await commands.choose('folder')
      if (!folder) return
      const one = await commands.otherInstances(folder)
      if (!one.items.length) {
        failure.value = i18n.global.t('other.unknown')
        return
      }
      found.value = [...(found.value ?? []).filter((other) => other.folder !== one.folder), one]
      byHand.value = [...byHand.value, one.folder]
      if (!from.value.includes(one.folder)) toggle(one.folder)
    } catch (error) {
      failure.value = errorCode(error) === 'not_found' ? i18n.global.t('other.unknown') : errorText(error)
    }
  }
  const isChosen = (folder: string, item: OtherInstance) => chosen.value.some((one) => one.folder === folder && one.item.id === item.id)
  function choose(folder: string, items: readonly OtherInstance[], on: boolean): void {
    const rest = chosen.value.filter((one) => one.folder !== folder || !items.some(({ id }) => id === one.item.id))
    chosen.value = on ? [...rest, ...items.map((item) => ({ folder, item }))] : rest
    if (!risky.value.length) withCommands.value = false
  }
  function goOn(): void {
    // Those of a launcher that is no longer chosen are not brought.
    chosen.value = chosen.value.filter(({ folder }) => from.value.includes(folder))
    step.value = 'which'
  }
  function bring(): void {
    void copy(chosen.value, withCommands.value)
  }
  return { found, step, from, chosen, withCommands, failure, sources, lists, risky, ready, start, toggle, look, isChosen, choose, goOn, bring }
}
export type Others = ReturnType<typeof useOthers>
