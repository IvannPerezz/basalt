<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorCode, errorText } from '../errors'
import { commands, type GameVersion, type Loader, type LoaderVersion } from '../ipc/bindings'
import { dialogs } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import CollapseBox from '../ui/CollapseBox.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import IconPicker from './IconPicker.vue'
import { loaderNames, preselected, type LoaderChoice } from './loaders'
import type { Choice } from './PickList.vue'
import VersionPicker from './VersionPicker.vue'

const { t } = useI18n()
const router = useRouter()
const instances = useInstances()

const name = ref('')
const icon = ref<string | null>(null)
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
const creating = ref(false)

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

const suggested = computed(() => `${loaderNames[loader.value]} ${game.value}`.trim())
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
  loadingVersions.value = false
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
  loaderVersion.value = preselected(list)?.version ?? ''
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
watch(
  () => dialogs.create,
  (open) => {
    if (!open) return
    name.value = ''
    icon.value = null
    failure.value = ''
    if (!ready.value) load()
  },
)

async function create(): Promise<void> {
  if (!ready.value || creating.value) return
  creating.value = true
  failure.value = ''
  try {
    const { id } = await instances.create({
      name: name.value.trim() || suggested.value,
      icon: icon.value,
      game: game.value,
      loader: loader.value === 'vanilla' ? null : { kind: loader.value, version: loaderVersion.value },
    })
    dialogs.create = false
    void instances.install(id)
    await router.push({ name: 'instance', params: { id } })
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    creating.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.create" :title="t('create.title')" :origin="dialogs.origin">
    <form id="create" class="grid gap-4" @submit.prevent="create">
      <div class="flex items-center gap-4">
        <IconPicker v-model="icon" :name="name || suggested" />
        <label class="grid flex-1 gap-1.5">
          <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
          <span class="field">
            <input v-model="name" autofocus maxlength="64" :placeholder="suggested">
          </span>
        </label>
      </div>
      <div class="grid gap-1.5">
        <span class="font-semibold text-strong">{{ t('create.loader') }}</span>
        <UiTabs v-model="loader" :options="loaderOptions" :label="t('create.loader')" role="radiogroup" separate />
      </div>
      <div>
        <VersionPicker
          v-model="game"
          :choices="gameChoices"
          :label="t('create.game')"
          :loading="loadingGames"
          :empty="t('create.no_games')"
        >
          <label class="mt-3 flex items-center gap-2.5">
            <ToggleSwitch v-model="everything" :label="t('create.everything')" /> {{ t('create.everything') }}
          </label>
        </VersionPicker>
        <CollapseBox :open="loader !== 'vanilla'">
          <div class="pt-2">
            <VersionPicker
              v-model="loaderVersion"
              :choices="versionChoices"
              :label="t('create.loader_version', { loader: lastLoader })"
              :loading="loadingGames || loadingVersions"
              :empty="t('create.no_versions')"
            />
          </div>
        </CollapseBox>
      </div>
      <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ failure }}
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </p>
    </form>
    <template #actions>
      <UiButton @click="dialogs.create = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="create" variant="primary" :disabled="!ready" :loading="creating">
        {{ t('create.confirm') }}
      </UiButton>
    </template>
  </UiModal>
</template>
