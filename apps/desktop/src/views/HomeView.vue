<script lang="ts">
/** The player is born again each time that the app opens, but only once. */
let greeted = false
</script>

<script setup lang="ts">
import { Earth, FolderInput, LogIn, Plus, Server, Settings } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { I18nT, useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import InstanceCard from '../instance/InstanceCard.vue'
import InstanceIcon from '../instance/InstanceIcon.vue'
import InstancePlay from '../instance/InstancePlay.vue'
import { describe } from '../instance/loaders'
import { useRecentPlaces } from '../instance/recentPlaces'
import RecentPlaces from '../instance/RecentPlaces.vue'
import { commands, type SkinFile } from '../ipc/bindings'
import { motionLevel, motionOf, vPress } from '../motion'
import { openCreate, openImport, openOptions } from '../shell/dialogs'
import LoadGate from '../shell/LoadGate.vue'
import SkinViewer from '../skins/SkinViewer.vue'
import { useAccounts } from '../stores/accounts'
import { useApp } from '../stores/app'
import { useInstances } from '../stores/instances'
import PixelText from '../ui/PixelText.vue'
import UiButton from '../ui/UiButton.vue'
import WordMark from '../ui/WordMark.vue'

const { t } = useI18n()
const { ago, duration } = useFormat()
const app = useApp()
const lastPlayed = computed(() => {
  const one = last.value
  if (!one?.last_played) return t('instance.never')
  const when = ago(one.last_played)
  return app.settings?.playtime === false ? when : t('home.played', { ago: when, time: duration(one.played_seconds) })
})
const instances = useInstances()
const accounts = useAccounts()

const last = computed(() => instances.recent[0])
const signedOut = computed(() => accounts.loaded && !accounts.active)
const others = computed(() => instances.recent.slice(1, 6))

const places = useRecentPlaces()
/** The one of the instance above goes next to its button. */
const lastPlace = computed(() => places.value.find((place) => place.instance === last.value?.id))
const otherPlaces = computed(() => places.value.filter((place) => place !== lastPlace.value))

/** Nothing is shown until it is known who is here, or the page would jump. */
const ready = ref(greeted)
const skin = ref<SkinFile>()
/** Without a skin to show, the statue stays. */
const stone = ref(signedOut.value)
/** From the moment that somebody signs in here, or opens the app, until the stone has fallen. */
const greeting = ref(false)
/** The app has just been opened. */
const opening = ref(false)
const birth = ref<'waking' | 'breaking'>()
let timer: ReturnType<typeof setTimeout> | undefined

async function skinOf(id: string): Promise<SkinFile | null> {
  try {
    return await commands.accountSkin(id)
  } catch (error) {
    console.warn(error)
    return null
  }
}
/** The app opens with somebody signed in. */
async function open(id: string): Promise<void> {
  greeted = true
  const found = await skinOf(id)
  if (!instances.loaded) {
    await new Promise<void>((resolve) => {
      watch(() => instances.loaded, () => resolve(), { once: true })
    })
  }
  if (accounts.active?.id === id) {
    skin.value = found ?? undefined
    stone.value = true
    greeting.value = opening.value = found !== null && motionLevel() === 'full'
  }
  ready.value = true
  await nextTick()
  if (accounts.active?.id === id) stone.value = !found
}
async function loadSkin(id: string): Promise<void> {
  const found = await skinOf(id)
  if (accounts.active?.id !== id) return
  skin.value = found ?? undefined
  await nextTick()
  stone.value = !found
  if (!found) finish()
}
function finish(): void {
  birth.value = undefined
  clearTimeout(timer)
  timer = setTimeout(() => (greeting.value = false), motionLevel() === 'full' ? 250 : 0)
}
watch(
  () => accounts.active,
  (now, before) => {
    if (now && !greeted) void open(now.id)
    else if (now) {
      // Only who signs in here, not the start of the app.
      if (stone.value && !before) greeting.value = true
      void loadSkin(now.id)
    } else if (accounts.loaded) {
      skin.value = undefined
      stone.value = true
      greeting.value = false
    }
  },
  { immediate: true },
)
watch(
  signedOut,
  (out) => {
    if (out) stone.value = greeted = ready.value = true
  },
  { immediate: true },
)
/** Who has already seen it does not have to wait. */
function skip(): void {
  greeting.value = false
}
const onKey = (event: KeyboardEvent) => event.key === 'Escape' && skip()
onMounted(() => addEventListener('keydown', onKey))
onBeforeUnmount(() => {
  clearTimeout(timer)
  removeEventListener('keydown', onKey)
})

/** What the left side says. */
const scene = computed(() => {
  if (signedOut.value) return 'out'
  if (greeting.value) return 'hello'
  return last.value ? 'play' : 'empty'
})
const words = useTemplateRef('words')
const first = useTemplateRef('first')
watch(scene, async (now, before) => {
  await nextTick()
  // The greeting stays, and only the button comes.
  const element = now === 'empty' && before === 'hello' ? first.value : words.value
  if (!element) return
  const motion = motionOf(element)
  motion.set({ y: 14, opacity: 0 })
  void motion.to({ y: 0, opacity: 1 }, 'ui')
})

const place = useTemplateRef('place')
const hero = useTemplateRef('hero')
const rest = useTemplateRef('rest')
const figure = useTemplateRef('figure')
/** Heights of the picture, while it takes the whole page: the one that it had and the one of the page. */
const whole = ref<{ small: number; full: number; width: number }>()
/** Height of the player, compared to the one of the picture. The same as in the style. */
const TALL = 1.61

/** There is nothing under the picture, which takes the whole page. */
const alone = computed(() => !last.value || signedOut.value)
/** The player comes closer when it stops being the only thing here. */
const size = computed(() => (alone.value || scene.value === 'play' ? 1 : 0.62))
const figureAt = computed(() => {
  if (!whole.value) return { scale: size.value, y: 0 }
  const { small, full } = whole.value
  // As tall as the page, or the pieces that fly would be cut before its edge.
  if (scene.value === 'hello') return { scale: 1, y: 0 }
  return { scale: (size.value * TALL * small) / full, y: 0 }
})
watch(figure, (element) => element && motionOf(element).set(figureAt.value))
/** The figure is then as tall as the picture, so the player has to look the same. */
watch(
  alone,
  (on) => {
    if (!figure.value) return
    const motion = motionOf(figure.value)
    motion.set({ scale: on ? motion.get('scale') * TALL : motion.get('scale') / TALL })
    if (!whole.value && !greeting.value) void motion.to(figureAt.value, 'ui')
  },
  { flush: 'post' },
)
/** The light of its place, which in a taller picture would be larger. */
const glow = computed(() => {
  if (!whole.value) return undefined
  const { small, width } = whole.value
  const radius = Math.hypot(width * 0.76, small * 0.62)
  return { '--glow': `${radius}px at 76% ${small * 0.62}px` }
})

async function grow(): Promise<void> {
  const page = place.value?.closest('main')
  if (!place.value || !page || !last.value || motionLevel() !== 'full') return
  const small = place.value.offsetHeight
  const { paddingTop } = getComputedStyle(page)
  // Without the margins of this page.
  const full = page.clientHeight - parseFloat(paddingTop) - 48
  if (full <= small) return
  page.scrollTop = 0
  whole.value = { small, full, width: place.value.offsetWidth }
  await nextTick()
  if (!hero.value || !figure.value || !rest.value) return
  // The picture had the whole page already, or the app has just opened.
  motionOf(hero.value).set({ clipBottom: 0 })
  motionOf(rest.value).set({ y: 60, opacity: 0 })
  motionOf(figure.value).set(figureAt.value)
}
/** After signing out there is only the statue. */
watch(signedOut, async (out) => {
  const small = place.value?.offsetHeight
  if (!out || !small || !hero.value) return
  whole.value = undefined
  await nextTick()
  const full = place.value.offsetHeight
  if (full <= small) return
  motionOf(hero.value).set({ clipBottom: full - small })
  void motionOf(hero.value).to({ clipBottom: 0 }, 'scene')
  if (!figure.value) return
  motionOf(figure.value).set({ scale: (TALL * small) / full, y: 0 })
  void motionOf(figure.value).to(figureAt.value, 'scene')
})
/** The picture goes back to its place, and the rest of the page comes with it. */
async function shrink(): Promise<void> {
  if (!hero.value || !figure.value || !rest.value) return
  if (!whole.value) return void motionOf(figure.value).to(figureAt.value, 'ui')
  const { small, full } = whole.value
  void motionOf(figure.value).to(figureAt.value, 'scene')
  void motionOf(rest.value).to({ y: 0, opacity: 1 }, 'scene')
  if (!(await motionOf(hero.value).to({ clipBottom: full - small }, 'scene'))) return
  whole.value = undefined
  await nextTick()
  if (hero.value) motionOf(hero.value).set({ clipBottom: 0 })
  if (figure.value) motionOf(figure.value).set(figureAt.value)
}
watch(greeting, (on) => void (on ? grow() : shrink()), { flush: 'post' })
watch(size, () => !whole.value && !greeting.value && figure.value && void motionOf(figure.value).to(figureAt.value, 'ui'))
</script>

<template>
  <div class="flex min-h-full flex-col gap-6 p-6">
    <LoadGate>
      <div ref="place" class="place" :class="{ alone, invisible: !ready }" :style="whole && { height: `${whole.small}px` }">
        <section ref="hero" class="hero" :class="{ whole }" :style="whole && { height: `${whole.full}px` }" data-instance @pointerdown="skip">
          <div class="glow" :class="[birth, { off: whole && greeting }]" :style="glow" />
          <div class="glow large-glow" :class="[birth, { on: whole && greeting }]" />
          <template v-if="birth === 'breaking'"><div class="flash" /><div class="ring" /></template>
          <div v-if="ready" class="stage">
            <div ref="figure" class="figure">
              <SkinViewer
                :texture="skin?.texture"
                :variant="skin?.variant ?? 'classic'"
                :stone
                :eager="opening"
                :label="t(stone ? 'home.statue' : 'skins.preview')"
                @waking="birth = 'waking'"
                @breaking="birth = 'breaking'"
                @revealed="finish"
              />
            </div>
          </div>

          <div ref="words" class="words" :class="{ middle: scene !== 'play', out: scene === 'out' }" :style="whole && !greeting && { height: `${whole.small}px`, alignSelf: 'start' }">
            <template v-if="scene === 'out'">
              <h1><WordMark class="w-full" /></h1>
              <div class="flex flex-wrap justify-center gap-4">
                <UiButton variant="primary" class="large" @click="accounts.askToSignIn()"><LogIn /> {{ t('account.sign_in') }}</UiButton>
                <UiButton class="large" @click="accounts.askToSignIn(undefined, true)">{{ t('account.use_code') }}</UiButton>
              </div>
            </template>
            <template v-else-if="scene !== 'play'">
              <I18nT keypath="account.welcome" tag="h1" scope="global" class="hello" role="status">
                <template #name><PixelText :text="accounts.active?.name ?? ''" /></template>
              </I18nT>
              <!-- Its room is kept while the stone breaks, so the greeting does not move. -->
              <div v-if="!last" ref="first" class="flex flex-wrap justify-center gap-4" :class="{ invisible: greeting }">
                <UiButton variant="primary" class="large" @click="openCreate"><Plus /> {{ t('create.title') }}</UiButton>
                <UiButton class="large" @click="openImport"><FolderInput /> {{ t('other.title') }}</UiButton>
              </div>
            </template>
            <template v-else-if="last">
              <p v-if="accounts.active" class="text-base">{{ t('account.welcome', { name: accounts.active.name }) }}</p>
              <div class="flex items-center gap-5">
                <InstanceIcon :instance="last" :size="84" />
                <div class="min-w-0">
                  <h1 class="truncate text-3xl">
                    <RouterLink :to="{ name: 'instance', params: { id: last.id } }">{{ last.name }}</RouterLink>
                  </h1>
                  <p class="mt-1">{{ describe(last) }}</p>
                  <p class="text-soft">
                    {{ lastPlayed }}
                  </p>
                </div>
              </div>
              <div class="flex flex-wrap items-center gap-2">
                <InstancePlay :instance="last" />
                <UiButton
                  v-if="lastPlace"
                  :disabled="Boolean(last.activity)"
                  :aria-label="t(lastPlace.target.type === 'world' ? 'worlds.play' : 'servers.play', { name: lastPlace.name })"
                  @click="instances.play(last.id, lastPlace.target)"
                >
                  <Earth v-if="lastPlace.target.type === 'world'" /><Server v-else /> <span class="max-w-52 truncate">{{ lastPlace.name }}</span>
                </UiButton>
                <UiButton icon :aria-label="t('instance.options')" @click="openOptions(last.id)"><Settings /></UiButton>
              </div>
            </template>
          </div>
        </section>
      </div>

      <div v-show="!alone" ref="rest" class="flex flex-col gap-6" :class="{ invisible: !ready }" :inert="greeting">
        <section v-if="last">
          <h2 class="mb-3 text-lg">{{ t('home.others') }}</h2>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
            <InstanceCard v-for="instance in others" :key="instance.id" :instance />
            <button v-press type="button" class="create" @click="openCreate"><Plus :size="18" /> {{ t('create.title') }}</button>
          </div>
        </section>
        <RecentPlaces :places="otherPlaces" />
      </div>
    </LoadGate>
  </div>
</template>

<style scoped>
.place {
  position: relative;
  display: flex;
  min-height: 380px;
  flex: none;
}
.hero {
  --clip-round: var(--r-panel);

  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  overflow: hidden;
  border-radius: var(--r-panel);
  background: var(--surface-2);
}
.place.alone {
  flex: 1;
}
/* Over the rest of the page. */
.hero.whole {
  position: absolute;
  z-index: 5;
  top: 0;
  left: 0;
}
.hero.whole .figure,
.place.alone .figure {
  height: 100%;
}
.glow {
  position: absolute;
  inset: 0;
  background: radial-gradient(circle var(--glow, at 76% 62%), color-mix(in srgb, var(--accent) 34%, transparent), transparent 46%);
}
/* The light of the whole page leaves while the one of its place comes. */
.glow {
  transition: opacity 0.45s ease-out;
}
.glow.off,
.large-glow {
  opacity: 0;
}
.large-glow.on {
  opacity: 1;
}
.glow::after {
  position: absolute;
  inset: 0;
  background: radial-gradient(circle at 76% 58%, #ff6a1acc, #ff6a1a44 22%, transparent 52%);
  content: '';
  opacity: 0;
}
.glow.waking::after {
  animation: heat 1.2s ease-in both;
}
.glow.breaking::after {
  animation: cool 2.6s ease-out both;
}
@keyframes heat {
  35% {
    opacity: 0.35;
  }
  50% {
    opacity: 0.2;
  }
  100% {
    opacity: 0.85;
  }
}
@keyframes cool {
  0% {
    opacity: 1;
  }
  100% {
    opacity: 0;
  }
}
.flash,
.ring {
  position: absolute;
  top: 50%;
  left: 76%;
  border-radius: 50%;
  pointer-events: none;
}
.flash {
  width: 620px;
  height: 620px;
  margin: -310px;
  background: radial-gradient(circle, #fff3e0 0, #ffb072 22%, #ff6a1a66 45%, transparent 68%);
  animation: flash 0.75s ease-out both;
}
.ring {
  width: 300px;
  height: 300px;
  margin: -150px;
  border: 3px solid #ffb072;
  animation: ring 0.9s cubic-bezier(0.1, 0.7, 0.3, 1) both;
}
@keyframes flash {
  0% {
    opacity: 0;
    transform: scale(0.2);
  }
  18% {
    opacity: 0.95;
  }
  100% {
    opacity: 0;
    transform: scale(1.3);
  }
}
@keyframes ring {
  0% {
    opacity: 0.9;
    transform: scale(0.2);
  }
  100% {
    opacity: 0;
    transform: scale(3);
  }
}
/* The player is drawn large and made smaller, so it is always sharp. */
.stage {
  position: absolute;
  inset: 0 3% 0 auto;
  display: flex;
  width: 42%;
  align-items: flex-start;
  justify-content: center;
}
/* Wider than its place: the pieces fly up to 0.8 times its height to each side. */
.figure {
  height: 161%;
  flex: none;
  aspect-ratio: 1.64;
  transform-origin: top;
}
.words {
  position: relative;
  display: grid;
  width: 56%;
  align-content: center;
  justify-items: start;
  gap: 20px;
  padding: 40px 0 40px clamp(28px, 5%, 72px);
}
/* The name is the largest thing, over the ways to sign in. */
.words.middle {
  justify-items: center;
  gap: clamp(24px, 4%, 40px);
  padding-inline: 24px;
}
/* A bit smaller than the name of the app, which was there before. */
.hello {
  font-size: clamp(36px, 3.6vw, 84px);
  line-height: 1.15;
  overflow-wrap: anywhere;
  text-align: center;
}
.words.out h1 {
  width: max(384px, 56%);
}
.words.middle .large {
  height: 54px;
  padding-inline: 28px;
  font-size: 16px;
}
.words > * {
  max-width: 100%;
}
.large {
  height: 46px;
  padding-inline: 22px;
}
.create {
  display: flex;
  min-height: 80px;
  align-items: center;
  justify-content: center;
  gap: 10px;
  border-radius: var(--r-card);
  background: var(--surface-2);
  color: var(--text-strong);
  font-weight: 600;
}
.create:hover {
  background: var(--surface-3);
}
</style>
