<script setup lang="ts">
import { Check, Dices, ImagePlus, PackageOpen, SearchX, Trash2 } from '@lucide/vue'
import { computed, reactive, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { vPress } from '../motion'
import ColorPicker from '../ui/ColorPicker.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import BackgroundEditor from './BackgroundEditor.vue'
import { GRADIENTS, SOLID } from './backgrounds'
import { useGameSymbols } from './gameSymbols'
import { iconFromFile } from './icon'
import { noteOf, withNote } from './note'
import { background, drawContent, drawRecipe, MAX_LETTERS, paintUnder, plain, readRecipe, split, type Recipe } from './recipe'

const { name, origin = null } = defineProps<{ name: string; origin?: HTMLElement | null }>()
const open = defineModel<boolean>('open', { required: true })
const icon = defineModel<string | null>('icon', { required: true })
const { t } = useI18n()
const { textures, drawings, loading, load } = useGameSymbols()

type Kind = 'letters' | 'game' | 'image'
const kind = ref<Kind>('letters')
/** The background is apart: it stays the same under anything. */
const tab = ref<Kind | 'background'>('letters')
watch(tab, (value) => {
  // Without a picture yet, what was there stays.
  if (value !== 'background' && (value !== 'image' || image.value)) kind.value = value
})
const recipe = reactive<Recipe>(plain(''))
const image = ref<string | null>(null)
/** A picture keeps its transparent parts until a background is chosen. */
const painted = ref(false)
const symbol = ref<string | null>(null)
const search = ref('')
const input = useTemplateRef('input')
const saving = ref(false)

const tabs = computed(() => (['letters', 'game', 'image', 'background'] as const).map((value) => ({ value, label: t(`icon.${value}`) })))

watch(open, (isOpen) => {
  if (!isOpen) return
  const made = readRecipe(noteOf(icon.value) ?? '')
  Object.assign(recipe, made ?? plain(name))
  symbol.value = made?.symbol ?? null
  image.value = made ? null : icon.value
  tab.value = made?.symbol ? 'game' : image.value ? 'image' : 'letters'
  painted.value = false
  search.value = ''
}, { immediate: true })
watch([open, kind], () => open.value && kind.value === 'game' && get(false), { immediate: true })

async function get(download: boolean): Promise<void> {
  try {
    await load(download)
    symbol.value ??= drawings.value[0]?.symbol.id ?? null
  } catch (error) {
    report(error)
  }
}

const wanted = computed<Recipe>(() => ({ ...recipe, symbol: kind.value === 'game' ? symbol.value : null }))
const drawing = computed(() => drawings.value.find((one) => one.symbol.id === wanted.value.symbol))
/** What goes over the background, by itself. */
const content = computed(() => {
  if (!open.value) return ''
  if (kind.value === 'image') return image.value ?? ''
  return drawContent({ letters: recipe.letters, ink: recipe.ink, symbol: wanted.value.symbol }, drawing.value?.symbol, textures.value)
})
// Without its textures, it is seen as it was saved.
const lost = computed(() => Boolean(wanted.value.symbol) && !drawing.value)
const under = computed(() => (lost.value || (kind.value === 'image' && !painted.value) ? undefined : background(recipe)))
const over = computed(() => (lost.value ? icon.value : content.value))
const ready = computed(() => (kind.value === 'image' ? Boolean(image.value) : kind.value === 'letters' || drawings.value.length > 0))

const plainText = (text: string): string => text.normalize('NFD').replace(/\p{M}/gu, '').toLocaleLowerCase()
const label = (id: string): string => t(`icon.symbols.${id}`)
const groups = computed(() => {
  const text = plainText(search.value.trim())
  return (['blocks', 'items', 'mobs'] as const)
    .map((id) => ({
      id,
      found: drawings.value.filter((one) => one.symbol.group === id && plainText(label(one.symbol.id)).includes(text)),
    }))
    .filter(({ found }) => found.length)
})

function write(event: Event): void {
  const field = event.target as HTMLInputElement
  const text = split(field.value).slice(0, MAX_LETTERS).join('')
  if (field.value !== text && !(event as InputEvent).isComposing) field.value = text
  recipe.letters = text
}
function paint(change: Partial<Pick<Recipe, 'colors' | 'angle'>>): void {
  Object.assign(recipe, change)
  painted.value = true
}

const any = <T,>(list: readonly T[]): T | undefined => list[Math.floor(Math.random() * list.length)]
function random(): void {
  const colors = Math.random() < 0.3 ? any(SOLID.map((color) => [color] as [string])) : any(GRADIENTS)
  recipe.colors = [...(colors ?? recipe.colors)] as Recipe['colors']
  painted.value = true
  if (kind.value === 'game') symbol.value = any(drawings.value)?.symbol.id ?? symbol.value
}

async function read(file: File | undefined): Promise<void> {
  if (input.value) input.value.value = ''
  if (!file) return
  try {
    image.value = await iconFromFile(file)
    if (image.value) kind.value = 'image'
  } catch {
    notify('error', t('instance.bad_icon'))
  }
}
async function save(): Promise<void> {
  if (!ready.value || saving.value) return
  saving.value = true
  try {
    if (kind.value === 'image') icon.value = painted.value && image.value ? await paintUnder(image.value, recipe) : image.value
    else icon.value = withNote(drawRecipe(wanted.value, drawing.value?.symbol, textures.value), JSON.stringify(wanted.value))
    open.value = false
  } catch (error) {
    report(error)
  } finally {
    saving.value = false
  }
}
function reset(): void {
  icon.value = null
  open.value = false
}
</script>

<template>
  <UiModal v-model:open="open" :title="t('icon.title')" :origin large tall>
    <div class="body">
      <aside class="grid content-start justify-items-center gap-4">
        <span class="seen" :style="{ '--side': '148px', background: under }">
          <img v-if="over" :src="over" alt="">
        </span>
        <div class="flex items-end gap-3">
          <span v-for="side in [48, 32, 22]" :key="side" class="seen" :style="{ '--side': `${side}px`, background: under }">
            <img v-if="over" :src="over" alt="">
          </span>
        </div>
        <UiButton v-if="tab !== 'image'" @click="random"><Dices /> {{ t('icon.random') }}</UiButton>
      </aside>

      <div class="flex min-h-0 min-w-0 flex-col gap-4">
        <UiTabs v-model="tab" :options="tabs" :label="t('icon.picture')" role="radiogroup" separate class="flex-none" />

        <div v-if="tab === 'background'" class="list">
          <BackgroundEditor
            :colors="recipe.colors"
            :angle="recipe.angle"
            :content
            @update:colors="paint({ colors: $event })"
            @update:angle="paint({ angle: $event })"
          />
        </div>

        <div v-else-if="tab === 'letters'" class="list">
          <span class="field letters">
            <input
              :value="recipe.letters"
              :aria-label="t('icon.letters')"
              autocomplete="off"
              spellcheck="false"
              @input="write"
            >
          </span>
          <section class="grid gap-2.5">
            <h3 class="text-base">{{ t('icon.ink') }}</h3>
            <ColorPicker v-model="recipe.ink" class="max-w-80" />
          </section>
        </div>

        <template v-else-if="tab === 'game'">
          <div v-if="loading" class="tiles" aria-busy="true">
            <SkeletonBox v-for="n in 21" :key="n" class="aspect-square" />
          </div>
          <StateMessage v-else-if="!drawings.length" :icon="PackageOpen" :title="t('icon.missing')" :text="t('icon.missing_text')" fill>
            <UiButton variant="primary" @click="get(true)">{{ t('icon.download') }}</UiButton>
          </StateMessage>
          <template v-else>
            <span class="field flex-none"><input v-model="search" type="search" :placeholder="t('icon.search')" :aria-label="t('icon.search')"></span>
            <div class="list">
              <section v-for="group in groups" :key="group.id" class="grid gap-2">
                <h3 class="text-base">{{ t(`icon.${group.id}`) }}</h3>
                <div class="tiles">
                  <button
                    v-for="{ symbol: one, picture } in group.found"
                    :key="one.id"
                    v-press
                    type="button"
                    class="tile"
                    :class="{ on: one.id === symbol }"
                    :aria-pressed="one.id === symbol"
                    :aria-label="label(one.id)"
                    :title="label(one.id)"
                    @click="symbol = one.id"
                  >
                    <img :src="picture" alt="" draggable="false">
                    <Check v-if="one.id === symbol" :size="13" :stroke-width="3" />
                  </button>
                </div>
              </section>
              <StateMessage v-if="!groups.length" :icon="SearchX" :title="t('icon.none')" :text="t('icon.none_text')" />
            </div>
          </template>
        </template>

        <button v-else type="button" class="drop" @click="input?.click()" @dragover.prevent @drop.prevent="read($event.dataTransfer?.files[0])">
          <ImagePlus :size="26" /> {{ t('icon.choose') }}
        </button>
        <input ref="input" type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden @change="read(input?.files?.[0])">
      </div>
    </div>
    <template #actions>
      <UiButton v-if="icon" class="mr-auto" @click="reset"><Trash2 /> {{ t('icon.reset') }}</UiButton>
      <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton variant="primary" :disabled="!ready" :loading="saving" @click="save">{{ t('icon.save') }}</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.body {
  display: grid;
  min-height: 0;
  flex: 1;
  grid-template-columns: 168px minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  gap: 24px;
}
.seen {
  display: block;
  width: var(--side);
  height: var(--side);
  overflow: hidden;
  border-radius: 24%;
  background: var(--plain);
}
.seen img {
  width: 100%;
  height: 100%;
}
.letters {
  width: 160px;
}
.list {
  display: grid;
  min-height: 0;
  flex: 1;
  align-content: start;
  gap: 16px;
  overflow: auto;
  margin-right: -8px;
  padding: 2px 8px 2px 2px;
}
.tiles {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(58px, 1fr));
  gap: 8px;
}
.tile {
  position: relative;
  aspect-ratio: 1;
  border-radius: 14px;
  padding: 7px;
  background: var(--plain);
  transition: background-color 0.15s;
}
.tile:hover {
  background: var(--plain-hover);
}
.tile.on {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.tile img {
  width: 100%;
  height: 100%;
}
.tile svg {
  position: absolute;
  top: 5px;
  right: 5px;
  border-radius: 50%;
  padding: 1px;
  background: var(--accent-text);
  color: var(--surface-1);
}
.drop {
  display: grid;
  flex: 1;
  align-content: center;
  justify-items: center;
  gap: 10px;
  border: 1px dashed var(--plain-line);
  border-radius: var(--r-card);
  color: var(--text-strong);
  font-weight: 600;
  transition: background-color 0.15s;
}
.drop:hover {
  background: var(--plain);
}
</style>
