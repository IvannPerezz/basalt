<script setup lang="ts">
import { Ban, CircleAlert, Ellipsis, ImageDown, Pencil, Plus, RotateCcw, Shirt, Trash2, UserSearch } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type Look, type SavedSkin, type SkinFile, type SkinVariant } from '../ipc/bindings'
import { FlipGroup, vPress } from '../motion'
import DropCover from '../shell/DropCover.vue'
import { useDrops } from '../shell/drops'
import CapePicture from '../skins/CapePicture.vue'
import PlayerDialog from '../skins/PlayerDialog.vue'
import SkinDialog, { type SkinDraft } from '../skins/SkinDialog.vue'
import SkinFront from '../skins/SkinFront.vue'
import SkinViewer from '../skins/SkinViewer.vue'
import { useAccounts } from '../stores/accounts'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'

const { t } = useI18n()
const accounts = useAccounts()

interface Outfit {
  texture: string
  variant: SkinVariant
}
const same = (a?: Outfit, b?: Outfit) => a?.texture === b?.texture && a?.variant === b?.variant

const saved = ref<SavedSkin[]>()
const failure = ref('')
/** How the account looks now. */
const look = ref<Look>()
const lookFailure = ref('')
const looking = ref(false)

const worn = computed<Outfit | undefined>(() =>
  look.value?.skin ? { texture: look.value.skin, variant: look.value.variant } : undefined,
)
const wornCape = computed(() => look.value?.capes.find(({ active }) => active)?.id ?? null)
/** What is being tried on. Without it, it is what the account wears. */
const trying = ref<Outfit>()
const tryingCape = ref<string | null>()
const shown = computed<Outfit | undefined>(() => trying.value ?? worn.value ?? saved.value?.[0])
const shownCape = computed(() => (tryingCape.value === undefined ? wornCape.value : tryingCape.value))
const capeTexture = computed(() => look.value?.capes.find(({ id }) => id === shownCape.value)?.texture)

const newSkin = computed(() => trying.value !== undefined && !same(trying.value, worn.value))
const newCape = computed(() => tryingCape.value !== undefined && tryingCape.value !== wornCape.value)
/** The account wears something that is not kept. */
const loose = computed(() => (saved.value?.some((skin) => same(skin, worn.value)) ? undefined : worn.value))

async function loadSaved(): Promise<void> {
  try {
    saved.value = await commands.skins()
    failure.value = ''
  } catch (error) {
    failure.value = errorText(error)
  }
}
async function loadLook(): Promise<void> {
  const account = accounts.active?.id
  look.value = undefined
  lookFailure.value = ''
  trying.value = undefined
  tryingCape.value = undefined
  if (!account) return
  looking.value = true
  try {
    const answer = await commands.accountLook(account, null)
    if (account === accounts.active?.id) look.value = answer
  } catch (error) {
    if (account === accounts.active?.id) lookFailure.value = errorText(error)
  } finally {
    if (account === accounts.active?.id) looking.value = false
  }
}
onMounted(loadSaved)

const finding = ref(false)
/** Skins of the game, which are different for each kind of arms. */
const gameSkins = ref<SkinFile[]>([])
const arms = ref<SkinVariant>('classic')
const variants = computed(() => (['classic', 'slim'] as const).map((value) => ({ value, label: t(`skins.${value}`) })))
const ofGame = computed(() => gameSkins.value.filter(({ variant }) => variant === arms.value))
onMounted(async () => {
  try {
    gameSkins.value = await commands.gameSkins()
  } catch (error) {
    console.error(error)
  }
})
watch(() => accounts.active?.id, loadLook, { immediate: true })

const wearing = ref(false)
async function change(run: (account: string) => Promise<void>): Promise<void> {
  const account = accounts.active?.id
  if (!account || wearing.value) return
  wearing.value = true
  try {
    await run(account)
    notify('success', t('skins.changed'))
  } catch (error) {
    report(error)
  } finally {
    wearing.value = false
    // Also the face in the account card.
    void accounts.load()
  }
}
function wear(): void {
  if (!accounts.active) return accounts.askToSignIn()
  void change(async (account) => {
    if (newSkin.value && trying.value) {
      const { texture, variant } = trying.value
      look.value = await commands.accountLook(account, { type: 'skin', texture, variant })
      trying.value = undefined
    }
    if (newCape.value) {
      look.value = await commands.accountLook(account, { type: 'cape', id: tryingCape.value ?? null })
      tryingCape.value = undefined
    }
  })
}
const reset = () =>
  void change(async (account) => {
    look.value = await commands.accountLook(account, { type: 'default_skin' })
    trying.value = undefined
  })
function takeOff(): void {
  trying.value = undefined
  tryingCape.value = undefined
}

const draft = ref<SkinDraft>()
const editing = ref(false)
function edit(what: SkinDraft): void {
  draft.value = what
  editing.value = true
}
function kept(list: SavedSkin[], { texture, variant }: SkinDraft): void {
  saved.value = list
  trying.value = { texture, variant }
}
async function bring(file: string | undefined): Promise<void> {
  if (!file) return
  try {
    edit(await commands.readSkin(file))
  } catch (error) {
    report(error)
  }
}
async function browse(): Promise<void> {
  try {
    await bring((await commands.choose('skin'))[0])
  } catch (error) {
    report(error)
  }
}
const over = useDrops((paths) => void bring(paths.find((path) => /\.png$/i.test(path))))

const removing = ref<SavedSkin>()
const asking = ref(false)
async function remove(): Promise<void> {
  if (!removing.value) return
  try {
    const gone = removing.value
    saved.value = await commands.removeSkin(gone.id)
    if (same(trying.value, gone)) trying.value = undefined
  } catch (error) {
    report(error)
  }
  asking.value = false
}
const actions = (skin: SavedSkin): MenuItem[] => [
  { label: t('skins.edit'), icon: Pencil, action: () => edit({ ...skin }) },
  {
    label: t('skins.remove'),
    icon: Trash2,
    danger: true,
    separated: true,
    action: () => {
      removing.value = skin
      asking.value = true
    },
  },
]
const looseActions = computed<MenuItem[]>(() => [
  {
    label: t('skins.keep'),
    icon: ImageDown,
    action: () => loose.value && edit({ name: accounts.active?.name ?? '', ...loose.value }),
  },
  { label: t('skins.default'), icon: RotateCcw, disabled: wearing.value, action: reset },
])
</script>

<template>
  <div class="skins relative" :aria-label="t('nav.skins')">
    <aside class="stage">
      <div class="min-h-0 flex-1">
        <SkinViewer v-if="shown" :texture="shown.texture" :variant="shown.variant" :cape="capeTexture" :label="t('skins.preview')" />
        <SkeletonBox v-else-if="looking || (!saved && !failure)" class="h-full" />
        <StateMessage v-else class="h-full content-center" :icon="Shirt" :title="t('skins.empty')" :text="t('skins.empty_help')" />
      </div>
      <CollapseBox :open="newSkin || newCape">
        <div class="flex justify-center gap-2 pt-3">
          <UiButton variant="quiet" :disabled="wearing" @click="takeOff">{{ t('state.cancel') }}</UiButton>
          <UiButton variant="primary" :loading="wearing" @click="wear">
            {{ t(accounts.active ? 'skins.wear' : 'account.sign_in') }}
          </UiButton>
        </div>
      </CollapseBox>
    </aside>

    <div class="grid min-w-0 content-start gap-6">
      <div v-if="lookFailure" role="alert" class="flex flex-wrap items-center gap-3 rounded-card bg-surface-2 p-3">
        <CircleAlert :size="18" class="text-(--warn-text)" />
        <p class="min-w-48 flex-1">{{ lookFailure }}</p>
        <UiButton @click="loadLook">{{ t('state.retry') }}</UiButton>
      </div>
      <section>
        <h1 class="mb-3 text-xl">{{ t('skins.mine') }}</h1>
        <StateMessage v-if="failure" alert :icon="CircleAlert" :title="t('state.failed')" :text="failure">
          <UiButton @click="loadSaved">{{ t('state.retry') }}</UiButton>
        </StateMessage>
        <FlipGroup v-else class="cards">
          <button key="add" v-press type="button" class="card add" @click="browse">
            <Plus :size="26" /> {{ t('skins.add') }}
          </button>
          <button key="find" v-press type="button" class="card add" @click="finding = true">
            <UserSearch :size="26" /> {{ t('skins.of_player') }}
          </button>
          <div v-if="loose" key="loose" class="card" :class="{ on: same(shown, loose) }">
            <button v-press type="button" class="pick" :aria-pressed="same(shown, loose)" @click="trying = undefined">
              <SkinFront :texture="loose.texture" :variant="loose.variant" />
              <span class="name">{{ t('skins.current') }}</span>
            </button>
            <UiMenu v-slot="{ toggle, attrs }" :items="looseActions" :label="t('instance.actions', { name: t('skins.current') })">
              <UiButton icon variant="quiet" class="more" v-bind="attrs" :aria-label="t('instance.actions', { name: t('skins.current') })" @click="toggle">
                <Ellipsis />
              </UiButton>
            </UiMenu>
          </div>
          <div v-for="skin in saved" :key="skin.id" class="card" :class="{ on: same(shown, skin) }">
            <button v-press type="button" class="pick" :aria-pressed="same(shown, skin)" @click="trying = { texture: skin.texture, variant: skin.variant }">
              <SkinFront :texture="skin.texture" :variant="skin.variant" />
              <span class="name">{{ skin.name }}</span>
            </button>
            <span v-if="same(worn, skin)" class="worn">{{ t('skins.worn') }}</span>
            <UiMenu v-slot="{ toggle, attrs }" :items="actions(skin)" :label="t('instance.actions', { name: skin.name })">
              <UiButton icon variant="quiet" class="more" v-bind="attrs" :aria-label="t('instance.actions', { name: skin.name })" @click="toggle">
                <Ellipsis />
              </UiButton>
            </UiMenu>
          </div>
        </FlipGroup>
      </section>

      <section v-if="gameSkins.length">
        <div class="mb-3 flex flex-wrap items-center gap-3">
          <h2 class="mr-auto text-xl">{{ t('skins.of_game') }}</h2>
          <UiTabs v-model="arms" :options="variants" :label="t('skins.arms')" role="radiogroup" />
        </div>
        <div class="cards">
          <div v-for="skin in ofGame" :key="skin.name" class="card" :class="{ on: same(shown, skin) }">
            <button v-press type="button" class="pick" :aria-pressed="same(shown, skin)" @click="trying = { texture: skin.texture, variant: skin.variant }">
              <SkinFront :texture="skin.texture" :variant="skin.variant" />
              <span class="name">{{ skin.name }}</span>
            </button>
          </div>
        </div>
      </section>

      <section v-if="look?.capes.length">
        <h2 class="mb-3 text-xl">{{ t('skins.capes') }}</h2>
        <div class="cards capes">
          <div class="card" :class="{ on: shownCape === null }">
            <button v-press type="button" class="pick" :aria-pressed="shownCape === null" @click="tryingCape = null">
              <Ban class="blank text-soft" :size="26" />
              <span class="name">{{ t('skins.no_cape') }}</span>
            </button>
          </div>
          <div v-for="cape in look.capes" :key="cape.id" class="card" :class="{ on: shownCape === cape.id }">
            <button v-press type="button" class="pick" :aria-pressed="shownCape === cape.id" @click="tryingCape = cape.id">
              <CapePicture v-if="cape.texture" :texture="cape.texture" />
              <Shirt v-else class="blank text-soft" :size="26" />
              <span class="name">{{ cape.name || t('skins.cape') }}</span>
            </button>
          </div>
        </div>
      </section>
    </div>

    <DropCover v-if="over" :icon="ImageDown" :text="t('skins.drop')" />
    <PlayerDialog v-model:open="finding" @found="edit" />
    <SkinDialog v-model:open="editing" :draft @saved="kept" />
    <UiModal v-model:open="asking" :title="t('worlds.remove_title', { name: removing?.name ?? '' })">
      <p>{{ t('skins.remove_help') }}</p>
      <template #actions>
        <UiButton autofocus @click="asking = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="danger" @click="remove">{{ t('skins.remove') }}</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped>
.skins {
  display: grid;
  min-height: 100%;
  gap: 24px;
  grid-template-columns: minmax(220px, 320px) minmax(0, 1fr);
  padding: 24px;
}
.stage {
  position: sticky;
  top: 24px;
  display: flex;
  height: min(560px, calc(100vh - 100px));
  flex-direction: column;
  border-radius: var(--r-panel);
  padding: 12px;
  background: var(--surface-2);
}
.cards {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
}
.card {
  position: relative;
  min-width: 0;
  border-radius: var(--r-card);
  background: var(--surface-2);
  transition: box-shadow 0.2s;
}
.card:hover {
  background: var(--surface-3);
}
.card.on {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.pick {
  display: grid;
  width: 100%;
  justify-items: center;
  gap: 10px;
  border-radius: inherit;
  padding: 16px 10px 12px;
}
.pick canvas {
  height: 132px;
}
.capes canvas,
.blank {
  height: 96px;
}
.name {
  width: 100%;
  overflow: hidden;
  color: var(--text-strong);
  font-weight: 600;
  text-align: center;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.add {
  display: grid;
  min-height: 186px;
  align-content: center;
  justify-items: center;
  gap: 8px;
  color: var(--text-strong);
  font-weight: 600;
}
.more {
  position: absolute;
  top: 4px;
  right: 4px;
}
.worn {
  position: absolute;
  top: 10px;
  left: 10px;
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  color: var(--good-text);
  font-size: 12px;
  font-weight: 600;
  pointer-events: none;
}
</style>
