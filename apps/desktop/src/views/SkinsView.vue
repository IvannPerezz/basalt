<script setup lang="ts">
import { Ban, Check, CircleAlert, Ellipsis, ImageDown, Pencil, Plus, RotateCcw, Search, SearchX, Shirt, Shuffle, Star, Trash2, Upload, UserSearch } from '@lucide/vue'
import { computed, nextTick, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type Look, type NewLook, type SavedSkin, type SkinFile, type WornSkin } from '../ipc/bindings'
import { FlipGroup, motionOf, vPress } from '../motion'
import DropCover from '../shell/DropCover.vue'
import { useDrops } from '../shell/drops'
import CapePicture from '../skins/CapePicture.vue'
import PlayerDialog from '../skins/PlayerDialog.vue'
import SkinDialog, { type SkinDraft } from '../skins/SkinDialog.vue'
import SkinTile from '../skins/SkinTile.vue'
import SkinViewer from '../skins/SkinViewer.vue'
import { groupsOf, onShelf, same, type Outfit, type Shelf } from '../skins/wardrobe'
import WornList from '../skins/WornList.vue'
import { useAccounts } from '../stores/accounts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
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
const wornCape = computed(() => capes.value.find(({ active }) => active))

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
const nameOf = (outfit: Outfit) =>
  [...(saved.value ?? []), ...gameSkins.value].find((skin) => same(skin, outfit))?.name

/** The one that is seen large. Until the user picks another one, it is the one of the account. */
const picked = ref<Outfit & { id?: number }>()
const current = computed(() => picked.value ?? worn.value ?? saved.value?.[0])
/** If it is one that is kept. */
const kept = computed(() => {
  const list = saved.value ?? []
  return list.find(({ id }) => id === picked.value?.id) ?? list.find((skin) => same(skin, current.value))
})
const isWorn = computed(() => same(current.value, worn.value))
const isPicked = (skin: SavedSkin) => (kept.value ? kept.value.id === skin.id : false)
const title = computed(() => (current.value ? (kept.value?.name ?? nameOf(current.value) ?? (isWorn.value ? accounts.active?.name : undefined) ?? t('skins.unsaved')) : ''))
function pick({ texture, variant }: Outfit, id?: number): void {
  picked.value = id === undefined ? { texture, variant } : { texture, variant, id }
}
watch(() => accounts.active?.id, () => (picked.value = undefined))

const figure = useTemplateRef('figure')
watch([() => current.value?.texture, () => current.value?.variant], (_, [before]) => {
  if (!figure.value || !before) return
  const motion = motionOf(figure.value)
  motion.set({ scale: 0.95 })
  void motion.to({ scale: 1 }, 'ui')
})

const row = useTemplateRef('row')
watch(picked, async () => {
  await nextTick()
  row.value?.querySelector('.tile.picked')?.scrollIntoView({ behavior: 'smooth', block: 'nearest', inline: 'nearest' })
})
/** A normal wheel also moves the row, which only goes to the sides. */
function roll(event: WheelEvent): void {
  if (!row.value || event.deltaX || event.shiftKey || row.value.scrollWidth <= row.value.clientWidth) return
  event.preventDefault()
  row.value.scrollLeft += event.deltaY
}

const wearing = ref(false)
/** Each change is sent once. The services do not like to be asked often. */
async function change(what: NewLook): Promise<void> {
  const account = accounts.active?.id
  if (!account) return accounts.askToSignIn()
  if (wearing.value) return
  wearing.value = true
  try {
    look.value = await commands.accountLook(account, what)
    notify('success', t('skins.changed'))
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
function wear({ texture, variant }: Outfit): void {
  if (same(worn.value, { texture, variant })) editing.value = false
  else void change({ type: 'skin', texture, variant })
}

const draft = ref<SkinDraft>()
const editing = ref(false)
function edit(what: SkinDraft): void {
  draft.value = what
  editing.value = true
}
function surprise(): void {
  const all: (Outfit & { id?: number })[] = [...shown.value, ...shownOfGame.value]
  const others = all.filter((skin) => !same(skin, current.value))
  const chosen = others[Math.floor(Math.random() * others.length)]
  if (chosen) pick(chosen, chosen.id)
}
async function favorite({ id, name, variant, group, favorite }: SavedSkin): Promise<void> {
  try {
    saved.value = await commands.editSkin(id, { name, variant, group: group ?? null, favorite: !favorite })
  } catch (error) {
    report(error)
  }
}
function keep(list: SavedSkin[]): void {
  // What was just written is what is seen, also if its arms are others.
  const one = draft.value?.id === undefined ? list[0] : list.find(({ id }) => id === draft.value?.id)
  saved.value = list
  if (one) pick(one, one.id)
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
    picked.value = undefined
  } catch (error) {
    report(error)
  }
  asking.value = false
}
const actions = computed<MenuItem[]>(() => {
  const skin = kept.value
  return [
    ...(isWorn.value ? [{ label: t('skins.default'), icon: RotateCcw, disabled: wearing.value, action: () => void change({ type: 'default_skin' }) }] : []),
    ...(skin
      ? [
          {
            label: t('skins.remove'),
            icon: Trash2,
            danger: true,
            action: () => {
              removing.value = skin
              asking.value = true
            },
          },
        ]
      : []),
  ]
})
</script>

<template>
  <div class="page" :aria-label="t('nav.skins')">
    <div class="scene">
      <section class="side">
        <div v-if="lookFailure" role="alert" class="grid justify-items-start gap-2 rounded-card bg-(--plain) p-3">
          <p class="flex gap-2"><CircleAlert :size="18" class="mt-0.5 flex-none text-(--warn-text)" /> {{ lookFailure }}</p>
          <UiButton @click="loadLook">{{ t('state.retry') }}</UiButton>
        </div>
        <template v-if="current">
          <div class="h-8"><span v-if="isWorn" class="tag"><Check :size="16" /> {{ t('skins.worn') }}</span></div>
          <div>
            <div class="flex items-center gap-1">
              <h1 class="title truncate">{{ title }}</h1>
              <UiButton v-if="kept" icon variant="quiet" class="star" :class="{ on: kept.favorite }" :aria-label="t('skins.favorite', { name: title })" :aria-pressed="kept.favorite" @click="favorite(kept)"><Star /></UiButton>
            </div>
            <p v-if="kept?.group" class="mt-1 truncate text-soft">{{ kept.group }}</p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <UiButton v-if="!isWorn" variant="primary" :loading="wearing" @click="wear(current)">{{ t('skins.wear') }}</UiButton>
            <UiButton v-if="kept" @click="edit({ ...kept })"><Pencil /> {{ t('skins.change') }}</UiButton>
            <UiButton v-else @click="edit({ name: nameOf(current) ?? accounts.active?.name ?? '', ...current })"><ImageDown /> {{ t('skins.keep') }}</UiButton>
            <UiMenu v-if="actions.length" v-slot="{ toggle, attrs }" :items="actions" :label="t('instance.actions', { name: title })">
              <UiButton icon v-bind="attrs" :aria-label="t('instance.actions', { name: title })" @click="toggle"><Ellipsis /></UiButton>
            </UiMenu>
          </div>
        </template>
        <div v-if="capes.length" class="capes">
          <h2 class="mb-2.5 text-sm">{{ t('skins.capes') }}</h2>
          <div class="flex flex-wrap gap-2.5">
            <button v-for="cape in capes" :key="cape.id" v-press type="button" class="cape" :class="{ on: cape.active }" :aria-pressed="cape.active" :aria-label="cape.name || t('skins.cape')" :title="cape.name || t('skins.cape')" :disabled="wearing" @click="!cape.active && change({ type: 'cape', id: cape.id })">
              <CapePicture v-if="cape.texture" class="h-full" :texture="cape.texture" />
              <Shirt v-else :size="20" />
            </button>
            <button v-press type="button" class="cape" :class="{ on: !wornCape }" :aria-pressed="!wornCape" :aria-label="t('skins.no_cape')" :title="t('skins.no_cape')" :disabled="wearing" @click="wornCape && change({ type: 'cape', id: null })"><Ban :size="20" /></button>
          </div>
        </div>
      </section>

      <div class="relative min-w-0">
        <div ref="figure" class="figure">
          <SkinViewer :key="current ? 'skin' : 'stone'" :texture="current?.texture" :variant="current?.variant ?? 'classic'" :cape="wornCape?.texture" :stone="!current" column :label="t(current ? 'skins.preview' : 'home.statue')" />
        </div>
      </div>

      <div class="flex min-h-0 min-w-0 flex-col items-end gap-5">
        <div class="flex flex-none items-center gap-2">
          <UiButton icon :disabled="Boolean(nothing)" :aria-label="t('skins.random')" :title="t('skins.random')" @click="surprise"><Shuffle /></UiButton>
          <UiButton icon :aria-label="t('skins.of_player')" :title="t('skins.of_player')" @click="finding = true"><UserSearch /></UiButton>
          <UiButton variant="primary" @click="browse"><Plus /> {{ t('skins.add') }}</UiButton>
        </div>
        <WornList v-if="history.length" :list="history" :worn :picked="current" :name-of="nameOf" @pick="pick($event)" />
      </div>
    </div>

    <div class="relative flex items-center gap-4">
      <div class="min-w-0 flex-1 overflow-x-auto"><UiTabs v-model="shelf" class="shelves" :options="shelves" :label="t('nav.skins')" role="radiogroup" separate /></div>
      <label class="field w-56 flex-none">
        <Search :size="17" />
        <input v-model="search" type="search" :placeholder="t('skins.search')" :aria-label="t('skins.search')">
      </label>
    </div>

    <div ref="row" class="row relative" @wheel="roll">
      <StateMessage v-if="failure" class="m-auto" alert :icon="CircleAlert" :title="t('state.failed')" :text="failure">
        <UiButton @click="loadSaved">{{ t('state.retry') }}</UiButton>
      </StateMessage>
      <div v-else-if="!saved" class="tiles" aria-busy="true"><SkeletonBox v-for="i in 6" :key="i" class="h-(--tile) w-33" /></div>
      <StateMessage v-else-if="nothing && (search || shelf !== 'all')" class="m-auto" v-bind="nothing" />
      <FlipGroup v-else class="tiles">
        <SkinTile v-for="(skin, index) in shown" :key="skin.id" :outfit="skin" :name="skin.name" :picked="isPicked(skin)" :favorite="skin.favorite" :turned="index % 2 === 1" @click="pick(skin, skin.id)" />
        <SkinTile v-for="(skin, index) in shownOfGame" :key="`${skin.name}/${skin.variant}`" :outfit="skin" :name="skin.name" :picked="same(current, skin)" :turned="index % 2 === 1" @click="pick(skin)" />
        <button v-if="shelf === 'all' && !search" key="new" v-press type="button" class="drop" @click="browse"><Upload :size="22" /> {{ t('skins.drag') }}</button>
      </FlipGroup>
    </div>

    <DropCover v-if="over" :icon="ImageDown" :text="t('skins.drop')" />
    <PlayerDialog v-model:open="finding" @found="edit" />
    <SkinDialog v-model:open="editing" :draft :groups :cape="wornCape?.texture" :busy="wearing" @saved="keep" @wear="wear" />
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
.page {
  --tile: 156px;

  position: relative;
  display: grid;
  height: 100%;
  min-height: 500px;
  gap: 14px;
  grid-template-rows: minmax(0, 1fr) auto auto;
  padding: 28px 32px 20px;
  background: radial-gradient(ellipse 46% 56% at 50% 40%, color-mix(in srgb, var(--accent) 26%, transparent), transparent);
}
.scene {
  display: grid;
  min-height: 0;
  gap: 12px;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr) minmax(0, 1fr);
}
.side {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  gap: 14px;
}
/* The column goes on behind the names of the groups. */
.figure {
  position: absolute;
  inset: 0 0 -76px;
}
.title {
  font-size: clamp(26px, 3vw, 44px);
  line-height: 1.15;
}
.capes {
  margin-top: 14px;
}
.star.on {
  color: var(--warn-text);
}
.star.on :deep(svg) {
  fill: currentcolor;
}
.tag {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border-radius: var(--r-pill);
  padding: 6px 14px;
  background: color-mix(in srgb, var(--accent) 22%, var(--surface-2));
  color: var(--accent-text);
  font-size: 13px;
  font-weight: 600;
}
.cape {
  display: grid;
  width: 44px;
  height: 62px;
  place-items: center;
  border-radius: var(--r-area);
  padding: 5px;
  background: var(--plain);
  color: var(--text-soft);
}
.cape:hover {
  background: var(--plain-hover);
}
.cape.on {
  box-shadow: 0 0 0 2px var(--accent-text);
}
/* As wide as their names, because the user writes them. */
.page .shelves.separate {
  width: max-content;
  max-width: none;
  grid-auto-columns: auto;
}
.page .shelves.separate :deep(button) {
  padding-inline: 16px;
}
.row {
  display: flex;
  height: calc(var(--tile) + 12px);
  overflow: auto hidden;
}
.tiles {
  display: flex;
  height: var(--tile);
  gap: 12px;
}
.drop {
  display: grid;
  width: 132px;
  height: var(--tile);
  flex: none;
  place-content: center;
  justify-items: center;
  gap: 10px;
  border: 2px dashed var(--plain-line);
  border-radius: var(--r-panel);
  color: var(--text-strong);
  font-size: 13px;
  font-weight: 600;
}
.drop:hover {
  background: var(--plain);
}
@media (max-height: 660px) {
  .page {
    --tile: 118px;

    gap: 10px;
    padding-block: 18px 12px;
  }
  .side {
    gap: 8px;
  }
  .capes {
    margin-top: 2px;
  }
}
</style>
