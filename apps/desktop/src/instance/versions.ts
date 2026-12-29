import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorCode, errorText } from '../errors'
import { commands, type GameVersion, type InstanceView, type Loader, type LoaderVersion } from '../ipc/bindings'
import { loaderNames, preselected, type LoaderChoice } from './loaders'
import type { Choice } from './PickList.vue'

/** Choice of loader, version of the game and version of the loader. Each one limits the next. */
export function useVersions() {
  const { t } = useI18n()
  /** What an instance already has. */
  let known: Pick<InstanceView, 'game' | 'loader'> | undefined

  const loader = ref<LoaderChoice>('vanilla')
  const everything = ref(false)
  const game = ref('')
  const loaderVersion = ref('')

  const games = ref<GameVersion[]>([])
  /** Games of the chosen loader, or nothing if it is vanilla. */
  const supported = ref<ReadonlySet<string>>()
  const versions = ref<LoaderVersion[]>([])
  const loadingGames = ref(false)
  const loadingVersions = ref(false)
  const failure = ref('')

  const loaderOptions = (Object.keys(loaderNames) as LoaderChoice[]).map((value) => ({
    value,
    label: loaderNames[value],
  }))

  const gameChoices = computed<Choice[]>(() =>
    games.value
      .filter(({ id, kind }) => (everything.value || kind === 'release') && (supported.value?.has(id) ?? true))
      .map(({ id, kind }) => ({
        value: id,
        ...(kind !== 'release' && { tags: [{ text: kindName(kind) }] }),
      })),
  )
  function kindName(kind: string): string {
    if (kind === 'old_alpha') return 'Alpha'
    return kind === 'old_beta' ? 'Beta' : t('create.snapshot')
  }

  const versionChoices = computed<Choice[]>(() =>
    versions.value.map(({ version, channel, recommended, latest, unavailable }) => ({
      value: version,
      tags: [
        ...(recommended ? [{ text: t('create.recommended'), good: true }] : []),
        ...(latest ? [{ text: t('create.latest') }] : []),
        ...(channel === 'beta' ? [{ text: 'Beta' }] : [{ text: t('create.stable') }]),
      ],
      ...(unavailable && { disabled: t(`create.unavailable.${unavailable}`) }),
    })),
  )

  const ready = computed(
    () =>
      Boolean(game.value) &&
      !loadingGames.value &&
      !loadingVersions.value &&
      (loader.value === 'vanilla' || Boolean(loaderVersion.value)),
  )

  /** Each change makes the answers of the previous requests useless. */
  let request = 0

  async function ask<T>(work: () => Promise<T>, busy: typeof loadingGames): Promise<T | undefined> {
    const number = ++request
    loadingGames.value = false
    loadingVersions.value = false
    busy.value = true
    failure.value = ''
    try {
      const answer = await work()
      return number === request ? answer : undefined
    } catch (error) {
      if (number === request && errorCode(error) !== 'cancelled') failure.value = errorText(error)
      return undefined
    } finally {
      if (number === request) busy.value = false
    }
  }

  async function loadGames(): Promise<void> {
    const kind = loader.value
    versions.value = []
    loaderVersion.value = ''
    const answer = await ask(async () => {
      const all = games.value.length ? games.value : await commands.gameVersions()
      const some = kind === 'vanilla' ? undefined : new Set(await commands.loaderGames(kind))
      return { all, some }
    }, loadingGames)
    if (!answer) return
    games.value = answer.all
    supported.value = answer.some
    if (known && !answer.all.some(({ id, kind }) => id === known?.game && kind === 'release')) everything.value = true
    keepGame()
  }

  /** Keeps the chosen game if it is still offered, or takes the newest one. */
  function keepGame(): void {
    const before = game.value
    if (!gameChoices.value.some(({ value }) => value === before)) game.value = gameChoices.value[0]?.value ?? ''
    if (game.value === before) void loadVersions()
  }

  async function loadVersions(): Promise<void> {
    versions.value = []
    loaderVersion.value = ''
    const kind = loader.value
    if (kind === 'vanilla' || !game.value) return
    const list = await ask(() => commands.loaderVersions(kind as Loader, game.value), loadingVersions)
    if (!list) return
    versions.value = list
    const same = known?.loader?.kind === kind && list.find(({ version }) => version === known?.loader?.version)
    loaderVersion.value = (same || preselected(list))?.version ?? ''
  }

  function load(): void {
    if (!games.value.length || (loader.value !== 'vanilla' && !supported.value)) void loadGames()
    else void loadVersions()
  }

  /** Its row keeps its name while it closes. */
  const lastLoader = ref('')
  watch(loader, (now) => {
    if (now !== 'vanilla') lastLoader.value = loaderNames[now]
    supported.value = undefined
    void loadGames()
  })
  watch(game, () => void loadVersions())
  watch(everything, keepGame)

  /** Shows what an instance has now. */
  async function start(instance: Pick<InstanceView, 'game' | 'loader'>): Promise<void> {
    known = instance
    everything.value = false
    failure.value = ''
    loader.value = instance.loader?.kind ?? 'vanilla'
    game.value = instance.game
    supported.value = undefined
    // After the watchers of what has just changed.
    await nextTick()
    await loadGames()
  }

  return {
    loader,
    everything,
    game,
    loaderVersion,
    loadingGames,
    loadingVersions,
    failure,
    loaderOptions,
    gameChoices,
    versionChoices,
    ready,
    lastLoader,
    load,
    start,
  }
}
