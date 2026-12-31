<script setup lang="ts">
import { Earth, LogIn, Plus, Server, Settings } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import InstanceCard from '../instance/InstanceCard.vue'
import InstanceIcon from '../instance/InstanceIcon.vue'
import InstancePlay from '../instance/InstancePlay.vue'
import { describe } from '../instance/loaders'
import { useRecentPlaces } from '../instance/recentPlaces'
import RecentPlaces from '../instance/RecentPlaces.vue'
import { commands, type SkinFile } from '../ipc/bindings'
import { motionLevel, motionOf, vPress } from '../motion'
import { openCreate, openOptions } from '../shell/dialogs'
import LoadGate from '../shell/LoadGate.vue'
import SkinViewer from '../skins/SkinViewer.vue'
import { useAccounts } from '../stores/accounts'
import { useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import WordMark from '../ui/WordMark.vue'

const { t } = useI18n()
const { ago, duration } = useFormat()
const instances = useInstances()
const accounts = useAccounts()

const last = computed(() => instances.recent[0])
const signedOut = computed(() => accounts.loaded && !accounts.active)
const others = computed(() => (signedOut.value ? instances.recent.slice(0, 5) : instances.recent.slice(1, 6)))

const places = useRecentPlaces()
/** The one of the instance above goes next to its button. */
const lastPlace = computed(() =>
  signedOut.value ? undefined : places.value.find((place) => place.instance === last.value?.id),
)
const otherPlaces = computed(() => places.value.filter((place) => place !== lastPlace.value))

const skin = ref<SkinFile>()
/** Without a skin to show, the statue stays. */
const stone = ref(signedOut.value)
/** From the moment that somebody signs in here until the stone has fallen. */
const greeting = ref(false)
const birth = ref<'waking' | 'breaking'>()
let timer: ReturnType<typeof setTimeout> | undefined

async function loadSkin(id: string): Promise<void> {
  let found: SkinFile | null = null
  try {
    found = await commands.accountSkin(id)
  } catch (error) {
    console.warn(error)
  }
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
    if (now) {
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
watch(signedOut, (out) => out && (stone.value = true))
onBeforeUnmount(() => clearTimeout(timer))

/** What the left side says. */
const scene = computed(() => {
  if (signedOut.value) return 'out'
  if (greeting.value) return 'hello'
  return last.value ? 'play' : 'empty'
})
const words = useTemplateRef('words')
watch(scene, async () => {
  await nextTick()
  if (!words.value) return
  const motion = motionOf(words.value)
  motion.set({ y: 14, opacity: 0 })
  void motion.to({ y: 0, opacity: 1 }, 'ui')
})

/** The player comes closer when it stops being the only thing here. */
const figure = useTemplateRef('figure')
const size = computed(() => (scene.value === 'play' ? 1 : 0.62))
watch(figure, (element) => element && motionOf(element).set({ scale: size.value }))
watch(size, (scale) => figure.value && void motionOf(figure.value).to({ scale }, 'ui'))
</script>

<template>
  <div class="flex min-h-full flex-col gap-6 p-6">
    <LoadGate>
      <section class="hero" :class="{ alone: !last }" data-instance>
        <div class="glow" :class="birth" />
        <template v-if="birth === 'breaking'"><div class="flash" /><div class="ring" /></template>
        <div v-if="accounts.loaded" class="stage">
          <div ref="figure" class="figure">
            <SkinViewer
              :texture="skin?.texture"
              :variant="skin?.variant ?? 'classic'"
              :stone
              :label="t(stone ? 'home.statue' : 'skins.preview')"
              @waking="birth = 'waking'"
              @breaking="birth = 'breaking'"
              @revealed="finish"
            />
          </div>
        </div>

        <div ref="words" class="words">
          <template v-if="scene === 'out'">
            <h1><WordMark class="w-full max-w-86" /></h1>
            <div class="flex flex-wrap gap-3">
              <UiButton variant="primary" class="large" @click="accounts.askToSignIn()"><LogIn /> {{ t('account.sign_in') }}</UiButton>
              <UiButton class="large" @click="accounts.askToSignIn(undefined, true)">{{ t('account.use_code') }}</UiButton>
            </div>
          </template>
          <h1 v-else-if="scene === 'hello'" class="text-4xl" role="status">{{ t('account.welcome', { name: accounts.active?.name ?? '' }) }}</h1>
          <template v-else-if="scene === 'empty'">
            <h1 class="text-4xl">{{ accounts.active ? t('account.welcome', { name: accounts.active.name }) : t('library.empty') }}</h1>
            <p>{{ t('library.empty_help') }}</p>
            <UiButton variant="primary" class="large" @click="openCreate"><Plus /> {{ t('create.title') }}</UiButton>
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
                  {{ last.last_played ? t('home.played', { ago: ago(last.last_played), time: duration(last.played_seconds) }) : t('instance.never') }}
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

      <section v-if="last">
        <h2 class="mb-3 text-lg">{{ t(signedOut ? 'home.recent' : 'home.others') }}</h2>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
          <InstanceCard v-for="instance in others" :key="instance.id" :instance />
          <button v-press type="button" class="create" @click="openCreate"><Plus :size="18" /> {{ t('create.title') }}</button>
        </div>
      </section>
      <RecentPlaces :places="otherPlaces" />
    </LoadGate>
  </div>
</template>

<style scoped>
.hero {
  position: relative;
  display: flex;
  min-height: 380px;
  flex: none;
  align-items: center;
  overflow: hidden;
  border-radius: var(--r-panel);
  background: var(--surface-2);
}
.hero.alone {
  flex: 1;
}
.glow {
  position: absolute;
  inset: 0;
  background: radial-gradient(circle at 76% 62%, color-mix(in srgb, var(--accent) 34%, transparent), transparent 46%);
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
  width: 42%;
}
/* Wider than its place, so the pieces have where to fly. */
.figure {
  position: absolute;
  inset: 0 -43% auto;
  height: 161%;
  transform-origin: top;
}
.words {
  position: relative;
  display: grid;
  width: 56%;
  justify-items: start;
  gap: 20px;
  padding: 40px 0 40px clamp(28px, 5%, 72px);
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
