<script setup lang="ts">
import {
  Box,
  CloudOff,
  Copy,
  Ellipsis,
  FolderOpen,
  Package,
  Play,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Trash2,
} from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'

import { appearance } from '../appearance'
import { FlipGroup, motionLevel, motionOf, setTimeScale } from '../motion'
import DownloadIndicator from '../ui/DownloadIndicator.vue'
import PlayButton, { type PlayState } from '../ui/PlayButton.vue'
import ProgressBar from '../ui/ProgressBar.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import TabPanel from '../ui/TabPanel.vue'
import TitleBar from '../ui/TitleBar.vue'
import ToastList from '../ui/ToastList.vue'
import { notify } from '../ui/toasts'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiChip from '../ui/UiChip.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import WindowControls from '../ui/WindowControls.vue'
import DragDemo from './DragDemo.vue'

/**
 * Pieces of the interface, to be reviewed before building the screens. Only in development, so
 * its texts are not translated. Nothing here is connected to the engine.
 */
const designs = [
  { value: 'glass', label: 'Diseño 1' },
  { value: 'basalt', label: 'Diseño 2' },
] as const
const themes = [
  { value: 'dark', label: 'Oscuro' },
  { value: 'light', label: 'Claro' },
  { value: 'oled', label: 'OLED' },
  { value: 'system', label: 'Sistema' },
] as const
const levels = [
  { value: 'full', label: 'Completa' },
  { value: 'reduced', label: 'Reducida' },
  { value: 'none', label: 'Ninguna' },
] as const
const looks = [
  { value: 'mac', label: 'macOS' },
  { value: 'windows', label: 'Windows' },
] as const
const sources = [
  { value: 'modrinth', label: 'Modrinth' },
  { value: 'curseforge', label: 'CurseForge' },
  { value: 'both', label: 'Ambas' },
] as const
const tabs = [
  { value: 'content', label: 'Contenido', text: 'Mods, resource packs, data packs y shaders.' },
  { value: 'files', label: 'Archivos', text: 'La carpeta de la instancia.' },
  { value: 'quick', label: 'Quickplay', text: 'Servidores y mundos para entrar directamente.' },
  { value: 'logs', label: 'Logs', text: 'Lo que escribe el juego, en vivo.' },
] as const

const slow = ref(false)
watch(slow, (on) => setTimeScale(on ? 0.15 : 1))
onBeforeUnmount(() => setTimeScale(1))

const source = ref<(typeof sources)[number]['value']>('modrinth')
const tab = ref<(typeof tabs)[number]['value']>('content')
const tabIndex = computed(() => tabs.findIndex(({ value }) => value === tab.value))
const filters = ref([true, false, false])
const filterNames = ['Fabric', 'Optimización', 'Cliente']
const switches = ref([true, false])

const modal = ref(false)
const confirm = ref(false)
const origin = ref<HTMLElement | null>(null)
function openFrom(event: MouseEvent): void {
  origin.value = event.currentTarget as HTMLElement
  modal.value = true
}

const menu: MenuItem[] = [
  { label: 'Jugar', icon: Play, action: () => notify('info', 'Jugar') },
  { label: 'Abrir carpeta', icon: FolderOpen, action: () => notify('info', 'Abrir carpeta') },
  { label: 'Duplicar', icon: Copy, action: () => notify('success', 'Instancia duplicada') },
  { label: 'Ajustes', icon: Settings, disabled: true, action: () => undefined },
  {
    label: 'Eliminar',
    icon: Trash2,
    danger: true,
    separated: true,
    action: () => (confirm.value = true),
  },
]

const play = ref<PlayState>('install')
const progress = ref(0)
let timer: ReturnType<typeof setInterval> | undefined
function install(): void {
  play.value = 'installing'
  progress.value = 0
  clearInterval(timer)
  timer = setInterval(() => {
    progress.value = Math.min(progress.value + 0.04 + Math.random() * 0.06, 1)
    if (progress.value < 1) return
    clearInterval(timer)
    play.value = 'play'
  }, 220)
}
function start(): void {
  play.value = 'starting'
  timer = setInterval(() => {
    clearInterval(timer)
    play.value = 'running'
  }, 1200)
}
onBeforeUnmount(() => clearInterval(timer))

const downloads = ref(0)
const indicator = useTemplateRef('indicator')
async function download(event: MouseEvent): Promise<void> {
  const card = (event.currentTarget as HTMLElement).closest('article')
  const icon = card?.querySelector<HTMLElement>('[data-icon]')
  if (icon) await indicator.value?.receive(icon)
  downloads.value++
}

const cards = useTemplateRef<HTMLElement[]>('cards')
const projects = ['Bosque tranquilo', 'Técnico 1.21', 'Survival con amigos']
function enter(): void {
  if (motionLevel() !== 'full') return
  cards.value?.slice(0, 8).forEach((card, index) => {
    motionOf(card).set({ y: 16, opacity: 0 })
    setTimeout(() => void motionOf(card).to({ y: 0, opacity: 1 }, 'pop'), index * 25)
  })
}
const lift = (event: PointerEvent, up: boolean) =>
  void motionOf(event.currentTarget as HTMLElement).to({ y: up && appearance.design === 'glass' ? -3 : 0 }, 'ui')
onMounted(enter)
</script>

<template>
  <TitleBar>
    <strong class="text-strong" data-tauri-drag-region>Basalt</strong>
    <span class="text-soft" data-tauri-drag-region>Galería de componentes</span>
    <UiTabs v-model="appearance.design" :options="designs" label="Diseño" class="ml-4" />
    <template #end>
      <DownloadIndicator ref="indicator" :count="downloads" label="Descargas" />
    </template>
  </TitleBar>

  <main class="h-screen overflow-y-auto pt-11">
    <div class="mx-auto grid max-w-5xl grid-cols-1 gap-x-6 gap-y-8 p-6 lg:grid-cols-2">
      <section class="flex flex-wrap items-end gap-x-6 gap-y-3 lg:col-span-2">
        <div>
          <p class="mb-1 text-soft">Tema</p>
          <UiTabs v-model="appearance.theme" :options="themes" label="Tema" role="radiogroup" />
        </div>
        <div>
          <p class="mb-1 text-soft">Animación</p>
          <UiTabs v-model="appearance.motion" :options="levels" label="Animación" role="radiogroup" />
        </div>
        <label class="flex h-9 items-center gap-2">
          <ToggleSwitch v-model="slow" label="Cámara lenta" /> Cámara lenta
        </label>
        <label class="flex h-9 items-center gap-2">
          <ToggleSwitch v-model="appearance.performance" label="Modo rendimiento" /> Modo rendimiento
        </label>
      </section>

      <section class="grid gap-3 lg:col-span-2">
        <h2 class="text-lg">Transparencia</h2>
        <!-- Stands for the picture of an instance. -->
        <div class="scenery relative h-72 overflow-hidden rounded-card">
          <div class="glass absolute top-4 left-4 flex gap-2 rounded-panel p-3">
            <UiMenu v-slot="{ toggle, attrs }" :items="menu" label="Menú sobre una imagen">
              <UiButton v-bind="attrs" @click="toggle"><Ellipsis /> Menú sobre la imagen</UiButton>
            </UiMenu>
            <UiButton variant="primary" @click="openFrom">Ventana sobre la imagen</UiButton>
          </div>
        </div>
      </section>

      <section class="grid content-start gap-3">
        <h2 class="text-lg">Botones de ventana</h2>
        <p class="text-soft">
          Los de verdad están arriba a la derecha. Cambia a otra ventana para verlos en gris.
        </p>
        <UiTabs
          v-model="appearance.windowButtons"
          :options="looks"
          label="Botones de ventana"
          role="radiogroup"
          class="justify-self-start"
        />
        <div class="grid grid-cols-2 gap-3">
          <figure v-for="focused in [true, false]" :key="String(focused)">
            <div class="flex h-14 items-center justify-center rounded-card bg-surface-2">
              <WindowControls :look="appearance.windowButtons" :focused :maximized="false" />
            </div>
            <figcaption class="mt-1 text-center text-soft">
              {{ focused ? 'Ventana activa' : 'En segundo plano' }}
            </figcaption>
          </figure>
        </div>
      </section>

      <section class="grid content-start gap-3">
        <h2 class="text-lg">Botones</h2>
        <div class="flex flex-wrap gap-2">
          <UiButton variant="primary"><Plus /> Crear instancia</UiButton>
          <UiButton>Secundario</UiButton>
          <UiButton variant="quiet">Discreto</UiButton>
          <UiButton variant="danger">Eliminar</UiButton>
          <UiButton loading>Guardando</UiButton>
          <UiButton disabled>Desactivado</UiButton>
          <UiButton icon aria-label="Ajustes"><Settings /></UiButton>
        </div>
        <h3 class="mt-2">Jugar</h3>
        <FlipGroup class="flex items-center gap-2">
          <PlayButton
            :state="play"
            :progress
            @install="install"
            @play="start"
            @stop="play = 'play'"
          />
          <UiButton icon aria-label="Ajustes de la instancia"><Settings /></UiButton>
          <UiButton variant="quiet" @click="play = 'install'">Volver a empezar</UiButton>
        </FlipGroup>
        <ProgressBar :value="progress" label="Instalación" />
      </section>

      <section class="grid content-start gap-3">
        <h2 class="text-lg">Pestañas</h2>
        <UiTabs v-model="source" :options="sources" label="Fuente" class="justify-self-start" />
        <UiTabs v-model="tab" :options="tabs" label="Instancia" class="justify-self-start" />
        <div class="overflow-hidden rounded-card bg-surface-2 p-4">
          <TabPanel :index="tabIndex">
            <h3>{{ tabs[tabIndex]?.label }}</h3>
            <p class="mt-1">{{ tabs[tabIndex]?.text }}</p>
          </TabPanel>
        </div>
      </section>

      <section class="grid content-start gap-3">
        <h2 class="text-lg">Filtros, interruptores y campos</h2>
        <FlipGroup class="flex flex-wrap gap-2">
          <UiChip v-for="(name, i) in filterNames" :key="name" v-model="filters[i]!">
            {{ name }}
          </UiChip>
        </FlipGroup>
        <div class="flex items-center gap-4">
          <ToggleSwitch v-model="switches[0]!" label="Ejemplo encendido" />
          <ToggleSwitch v-model="switches[1]!" label="Ejemplo apagado" />
          <span class="text-soft">Se pueden pulsar o arrastrar</span>
        </div>
        <label class="field">
          <Search :size="17" />
          <input type="search" placeholder="Buscar mods" aria-label="Buscar mods">
        </label>
        <textarea
          class="h-20 resize-none rounded-area bg-(--plain) p-3 text-strong select-text"
          placeholder="Notas de la instancia"
          aria-label="Notas"
        />
      </section>

      <section class="grid content-start gap-3">
        <h2 class="text-lg">Menús, ventanas y avisos</h2>
        <div class="flex flex-wrap gap-2">
          <UiMenu v-slot="{ toggle, attrs }" :items="menu" label="Acciones de la instancia">
            <UiButton v-bind="attrs" @click="toggle"><Ellipsis /> Menú</UiButton>
          </UiMenu>
          <UiButton icon variant="primary" aria-label="Crear instancia" @click="openFrom">
            <Plus />
          </UiButton>
          <UiButton @click="confirm = true">Confirmación</UiButton>
        </div>
        <div class="flex flex-wrap gap-2">
          <UiButton @click="notify('success', 'Sodium se ha instalado')">Aviso</UiButton>
          <UiButton @click="notify('error', 'No se pudo conectar. Revisa tu conexión')">
            Error
          </UiButton>
        </div>
      </section>

      <section class="grid content-start gap-3">
        <h2 class="text-lg">Arrastrar</h2>
        <DragDemo />
      </section>

      <section class="grid gap-3 lg:col-span-2">
        <div class="flex items-center gap-3">
          <h2 class="text-lg">Tarjetas</h2>
          <UiButton variant="quiet" @click="enter"><RefreshCw /> Repetir entrada</UiButton>
        </div>
        <div class="grid grid-cols-3 gap-3">
          <article
            v-for="(name, index) in projects"
            :key="name"
            ref="cards"
            class="flex items-center gap-3 rounded-card bg-surface-3 p-4"
            @pointerenter="lift($event, true)"
            @pointerleave="lift($event, false)"
          >
            <div
              data-icon
              class="grid size-12 flex-none place-items-center rounded-area bg-surface-5 text-strong"
            >
              <component :is="index === 1 ? Package : Box" />
            </div>
            <div class="min-w-0 flex-1">
              <h3 class="truncate text-base">{{ name }}</h3>
              <p class="truncate text-soft">Ejemplo</p>
            </div>
            <UiButton icon :aria-label="`Instalar ${name}`" @click="download"><Plus /></UiButton>
          </article>
        </div>
      </section>

      <section class="grid gap-3 lg:col-span-2">
        <h2 class="text-lg">Estados</h2>
        <div class="grid grid-cols-3 gap-3">
          <div class="flex items-center gap-3 rounded-card bg-surface-2 p-4">
            <SkeletonBox class="size-12" />
            <div class="grid flex-1 gap-2">
              <SkeletonBox class="h-4 w-3/4" /><SkeletonBox class="h-3 w-1/2" />
            </div>
          </div>
          <div class="rounded-card bg-surface-2">
            <StateMessage :icon="Box" title="Aún no hay instancias" text="Crea una para empezar a jugar.">
              <UiButton variant="primary" @click="openFrom">Crear instancia</UiButton>
            </StateMessage>
          </div>
          <div class="rounded-card bg-surface-2">
            <StateMessage :icon="CloudOff" title="Sin conexión" text="Puedes jugar con lo que ya está instalado.">
              <UiButton>Reintentar</UiButton>
            </StateMessage>
          </div>
        </div>
      </section>
    </div>
  </main>

  <UiModal v-model:open="modal" title="Crear instancia" :origin>
    <label class="field">
      <input placeholder="Nombre" aria-label="Nombre">
    </label>
    <div class="mt-3 flex items-center gap-2">
      <UiMenu v-slot="{ toggle, attrs }" :items="menu.slice(0, 3)" label="Loader">
        <UiButton v-bind="attrs" @click="toggle">Menú dentro de la ventana</UiButton>
      </UiMenu>
    </div>
    <template #actions>
      <UiButton @click="modal = false">Cancelar</UiButton>
      <UiButton variant="primary" @click="modal = false">Crear</UiButton>
    </template>
  </UiModal>
  <UiModal v-model:open="confirm" title="¿Eliminar esta instancia?">
    <p>Se borrarán sus mundos y su configuración. No se puede deshacer.</p>
    <template #actions>
      <UiButton @click="confirm = false">Cancelar</UiButton>
      <UiButton variant="danger" @click="confirm = false">Eliminar</UiButton>
    </template>
  </UiModal>
  <ToastList />
</template>

<style scoped>
.scenery {
  background:
    linear-gradient(168deg, transparent 72%, #3f8f3a 72.3%),
    linear-gradient(194deg, transparent 66%, #6cc04a 66.3%),
    linear-gradient(148deg, transparent 60%, #27607a 60.3%),
    radial-gradient(circle at 72% 34%, #fff3c4 0 34px, transparent 35px),
    linear-gradient(#3b6fe0, #f08bb4 55%, #ffb45e);
}
.field {
  display: flex;
  height: 38px;
  align-items: center;
  gap: 8px;
  border-radius: var(--r-pill);
  padding: 0 14px;
  background: var(--plain);
  box-shadow: inset 0 0 0 1px var(--plain-line);
}
.field:focus-within {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
.field input {
  min-width: 0;
  flex: 1;
  background: none;
  color: var(--text-strong);
  outline: none;
  user-select: text;
}
::placeholder {
  color: var(--text-soft);
}
</style>
