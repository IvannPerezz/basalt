<script setup lang="ts">
import { Ban, CircleAlert, ImageDown, Pencil, Plus, Search, SearchX, Shirt, Shuffle, Star, Trash2, Upload, UserSearch } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type Look, type NewLook, type SavedSkin, type SkinFile, type WornSkin } from '../ipc/bindings'
import { FlipGroup, vPress } from '../motion'
import DropCover from '../shell/DropCover.vue'
import { useDrops } from '../shell/drops'
import CapePicture from '../skins/CapePicture.vue'
import OutfitCard from '../skins/OutfitCard.vue'
import PlayerDialog from '../skins/PlayerDialog.vue'
import SkinDialog, { type SkinDraft } from '../skins/SkinDialog.vue'
import { capeFor, groupsOf, onShelf, same, type Outfit, type Shelf } from '../skins/wardrobe'
import WornList from '../skins/WornList.vue'
import { useAccounts } from '../stores/accounts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import type { MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'

const { t } = useI18n()
const accounts = useAccounts()

const saved = ref<SavedSkin[]>()
const failure = ref('')
/** How the account looks now. */
const look = ref<Look>()
const lookFailure = ref('')
const history = ref<WornSkin[]>([])
const gameSkins = ref<SkinFile[]>([])

const worn = computed<Outfit | undefined>(() =>
  look.value?.skin ? { texture: look.value.skin, variant: look.value.variant } : undefined,
)
const capes = computed(() => look.value?.capes ?? [])
const wornCape = computed(() => capes.value.find(({ active }) => active)?.id ?? null)

async function loadSaved(): Promise<void> {
  try {
    saved.value = await commands.skins()
    failure.value = ''
  } catch (error) {
    failure.value = errorText(error)
  }
}
async function loadHistory(account: string): Promise<void> {
  try {
    const list = await commands.wornSkins(account)
    if (account === accounts.active?.id) history.value = list
  } catch (error) {
    console.error(error)
  }
}
async function loadLook(): Promise<void> {
  const account = accounts.active?.id
  look.value = undefined
  lookFailure.value = ''
  history.value = []
  if (!account) return
  // What is here does not wait for the network.
  void loadHistory(account)
  try {
    const answer = await commands.accountLook(account, null)
    if (account !== accounts.active?.id) return
    look.value = answer
    await loadHistory(account)
  } catch (error) {
    if (account === accounts.active?.id) lookFailure.value = errorText(error)
  }
}
onMounted(loadSaved)
onMounted(async () => {
  try {
    gameSkins.value = await commands.gameSkins()
  } catch (error) {
    console.error(error)
  }
})
watch(() => accounts.active?.id, loadLook, { immediate: true })

const shelf = ref<Shelf>('all')
const search = ref('')
const groups = computed(() => groupsOf(saved.value ?? []))
const shelves = computed(() => [
  { value: 'all' as Shelf, label: t('skins.all') },
  { value: 'favorites' as Shelf, label: t('skins.favorites') },
  ...groups.value.map((name) => ({ value: `in:${name}` as Shelf, label: name })),
  ...(gameSkins.value.length ? [{ value: 'game' as Shelf, label: t('skins.of_game') }] : []),
])
// The last skin of a group can leave it.
watch(shelves, (all) => {
  if (!all.some(({ value }) => value === shelf.value)) shelf.value = 'all'
})
const shown = computed(() => onShelf(saved.value ?? [], shelf.value, search.value))
const shownOfGame = computed(() => {
  const text = search.value.trim().toLocaleLowerCase()
  return shelf.value === 'game' ? gameSkins.value.filter(({ name }) => name.toLocaleLowerCase().includes(text)) : []
})
const nothing = computed(() => {
  if (shown.value.length || shownOfGame.value.length) return undefined
  if (search.value.trim()) return { icon: SearchX, title: t('library.nothing'), text: t('skins.nothing_help') }
  if (shelf.value === 'favorites') return { icon: Star, title: t('skins.no_favorites'), text: t('skins.no_favorites_help') }
  return { icon: Shirt, title: t('skins.empty'), text: t('skins.empty_help') }
})
const arms = (outfit: Outfit) => t(outfit.variant === 'slim' ? 'skins.slim_arms' : 'skins.classic_arms')
const capeOf = (skin: SavedSkin) => capes.value.find(({ id }) => skin.cape.type === 'wear' && id === skin.cape.id)
const detail = (skin: SavedSkin) =>
  skin.cape.type === 'none' ? t('skins.no_cape') : (capeOf(skin)?.name ?? arms(skin))
const nameOf = (outfit: Outfit) =>
  [...(saved.value ?? []), ...gameSkins.value].find((skin) => same(skin, outfit))?.name

const wearing = ref(false)
/** Each change is sent once. The services do not like to be asked often. */
async function change(...changes: NewLook[]): Promise<void> {
  const account = accounts.active?.id
  if (!account) return accounts.askToSignIn()
  if (wearing.value) return
  wearing.value = true
  try {
    for (const one of changes) look.value = await commands.accountLook(account, one)
    if (changes.length) notify('success', t('skins.changed'))
    editing.value = false
  } catch (error) {
    report(error)
  } finally {
    wearing.value = false
    void loadHistory(account)
    // Also the face in the account card.
    void accounts.load()
  }
}
function wear({ texture, variant, cape }: Outfit & Pick<SkinDraft, 'cape'>): void {
  const id = capeFor(cape ?? { type: 'keep' }, capes.value)
  void change(
    ...(same(worn.value, { texture, variant }) ? [] : [{ type: 'skin' as const, texture, variant }]),
    ...(id === undefined || id === wornCape.value ? [] : [{ type: 'cape' as const, id }]),
  )
}

const draft = ref<SkinDraft>()
const editing = ref(false)
function edit(what: SkinDraft): void {
  draft.value = what
  editing.value = true
}
function surprise(): void {
  const others = [...shown.value, ...shownOfGame.value].filter((skin) => !same(skin, worn.value))
  const chosen = others[Math.floor(Math.random() * others.length)]
  if (chosen) edit({ ...chosen })
}
async function favorite({ id, name, variant, group, cape, favorite }: SavedSkin): Promise<void> {
  try {
    saved.value = await commands.editSkin(id, { name, variant, group: group ?? null, cape, favorite: !favorite })
  } catch (error) {
    report(error)
  }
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
const finding = ref(false)
const over = useDrops((paths) => void bring(paths.find((path) => /\.png$/i.test(path))))

const removing = ref<SavedSkin>()
const asking = ref(false)
async function remove(): Promise<void> {
  if (!removing.value) return
  try {
    saved.value = await commands.removeSkin(removing.value.id)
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
</script>

<template>
  <div class="wardrobe" :aria-label="t('nav.skins')">
    <header class="flex flex-wrap items-center gap-2">
      <h1 class="mr-auto text-xl">{{ t('skins.wardrobe') }}</h1>
      <UiButton :disabled="Boolean(nothing)" @click="surprise"><Shuffle /> {{ t('skins.random') }}</UiButton>
      <UiButton @click="finding = true"><UserSearch /> {{ t('skins.of_player') }}</UiButton>
      <UiButton variant="primary" @click="browse"><Plus /> {{ t('skins.add') }}</UiButton>
    </header>
    <div class="flex flex-wrap items-center gap-3">
      <div class="min-w-0 max-w-full overflow-x-auto"><UiTabs v-model="shelf" class="shelves" :options="shelves" :label="t('skins.wardrobe')" role="radiogroup" separate /></div>
      <label class="field ml-auto w-64">
        <Search :size="17" />
        <input v-model="search" type="search" :placeholder="t('skins.search')" :aria-label="t('skins.search')">
      </label>
    </div>
    <div v-if="lookFailure" role="alert" class="flex flex-wrap items-center gap-3 rounded-card bg-surface-2 p-3">
      <CircleAlert :size="18" class="text-(--warn-text)" />
      <p class="min-w-48 flex-1">{{ lookFailure }}</p>
      <UiButton @click="loadLook">{{ t('state.retry') }}</UiButton>
    </div>

    <div class="columns">
      <div class="flex min-w-0 flex-col gap-6">
        <StateMessage v-if="failure" class="flex-1 content-center" alert :icon="CircleAlert" :title="t('state.failed')" :text="failure">
          <UiButton @click="loadSaved">{{ t('state.retry') }}</UiButton>
        </StateMessage>
        <div v-else-if="!saved" class="cards" aria-busy="true"><SkeletonBox v-for="i in 4" :key="i" class="h-76" /></div>
        <StateMessage v-else-if="nothing" class="flex-1 content-center" v-bind="nothing" />
        <FlipGroup v-else class="cards">
          <OutfitCard
            v-for="skin in shown"
            :key="skin.id"
            :outfit="skin"
            :name="skin.name"
            :detail="detail(skin)"
            :pose="skin.id"
            :cape="capeOf(skin)?.texture"
            :worn="same(worn, skin)"
            :favorite="skin.favorite"
            :actions="actions(skin)"
            :busy="wearing"
            @open="edit({ ...skin })"
            @wear="wear(skin)"
            @favorite="favorite(skin)"
          />
          <OutfitCard
            v-for="(skin, index) in shownOfGame"
            :key="`${skin.name}/${skin.variant}`"
            :outfit="skin"
            :name="skin.name"
            :detail="arms(skin)"
            :pose="index"
            :worn="same(worn, skin)"
            :busy="wearing"
            @open="edit({ ...skin })"
            @wear="wear(skin)"
          />
          <button v-if="shelf === 'all' && !search" key="new" v-press type="button" class="drop" @click="browse">
            <Upload :size="26" /> {{ t('skins.drag') }}
          </button>
        </FlipGroup>

        <section v-if="capes.length">
          <h2 class="mb-3 text-lg">{{ t('skins.capes') }}</h2>
          <div class="flex flex-wrap gap-3">
            <button v-press type="button" class="cape" :class="{ on: wornCape === null }" :aria-pressed="wornCape === null" :disabled="wearing" @click="wornCape !== null && change({ type: 'cape', id: null })">
              <Ban class="picture text-soft" :size="24" /> <span>{{ t('skins.no_cape') }}</span>
            </button>
            <button v-for="cape in capes" :key="cape.id" v-press type="button" class="cape" :class="{ on: cape.active }" :aria-pressed="cape.active" :disabled="wearing" @click="!cape.active && change({ type: 'cape', id: cape.id })">
              <CapePicture v-if="cape.texture" class="picture" :texture="cape.texture" />
              <Shirt v-else class="picture text-soft" :size="24" />
              <span>{{ cape.name || t('skins.cape') }}</span>
            </button>
          </div>
        </section>
      </div>
      <WornList :list="history" :worn :name-of="nameOf" :busy="wearing" @wear="wear" @keep="edit({ name: accounts.active?.name ?? '', ...$event })" @reset="change({ type: 'default_skin' })" />
    </div>

    <DropCover v-if="over" :icon="ImageDown" :text="t('skins.drop')" />
    <PlayerDialog v-model:open="finding" @found="edit" />
    <SkinDialog v-model:open="editing" :draft :groups :capes :worn-cape="wornCape" :busy="wearing" @saved="saved = $event" @wear="wear" />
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
.wardrobe {
  position: relative;
  display: flex;
  min-height: 100%;
  flex-direction: column;
  gap: 16px;
  padding: 24px;
}
.columns {
  display: grid;
  flex: 1;
  gap: 16px;
  grid-template-columns: minmax(0, 1fr) 264px;
}
/* As wide as their names, because the user writes them. */
.wardrobe .shelves.separate {
  width: max-content;
  max-width: none;
  grid-auto-columns: auto;
}
.wardrobe .shelves.separate :deep(button) {
  padding-inline: 16px;
}
.cards {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
}
.drop {
  display: grid;
  min-height: 240px;
  place-content: center;
  justify-items: center;
  gap: 12px;
  border: 2px dashed var(--plain-line);
  border-radius: var(--r-panel);
  color: var(--text-strong);
  font-weight: 600;
}
.drop:hover {
  background: var(--surface-2);
}
.cape {
  display: grid;
  width: 104px;
  justify-items: center;
  gap: 8px;
  border-radius: var(--r-card);
  padding: 12px 8px 10px;
  background: var(--surface-2);
  color: var(--text-strong);
  font-size: 13px;
  font-weight: 600;
}
.cape:hover {
  background: var(--surface-3);
}
.cape.on {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.cape span {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.picture {
  height: 72px;
}
@media (max-width: 1040px) {
  .columns {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
