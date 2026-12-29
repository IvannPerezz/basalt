<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { GameOptions, Hooks } from '../ipc/bindings'
import { useApp } from '../stores/app'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import { formatVariables, parseVariables } from './environment'
import OptionRow from './OptionRow.vue'

/** How to run the game: in general, or for one instance on top of the `general` options. */
const { general, part } = defineProps<{ general?: GameOptions; part?: 'java' | 'window' | 'hooks' }>()
const model = defineModel<GameOptions>({ required: true })
const { t } = useI18n()
const app = useApp()

const set = (change: Partial<GameOptions>) => (model.value = { ...model.value, ...change })

/** The switch of an option: turning it on starts from the value it had. */
function custom<K extends keyof GameOptions>(key: K, start: () => GameOptions[K]) {
  return computed({
    get: () => (model.value[key] ?? null) !== null,
    set: (on) => set({ [key]: on ? (general?.[key] ?? start()) : null }),
  })
}
const memory = custom('memory_mb', () => Math.min(4096, most.value))
const args = custom('jvm_args', () => '')
const env = custom('env', () => [])
const resolution = custom('resolution', () => ({ width: 1280, height: 720 }))
const fullscreen = custom('fullscreen', () => true)
const hooks = custom('hooks', () => ({ before: '', wrapper: '', after: '' }))

/** The system needs some memory too. */
const most = computed(() => {
  const total = app.info?.memory_mb || 16_384
  return Math.max(2048, Math.floor((total - 1024) / 256) * 256)
})
const gigabytes = (mb: number) => `${(mb / 1024).toLocaleString(undefined, { maximumFractionDigits: 2 })} GB`

const inherited = computed(() => {
  const same = t('options.as_general')
  /** The general value, or what happens without one. */
  const show = (value: string | undefined, without = t('options.default')) =>
    general ? `${same}: ${value || without}` : without
  const size = general?.resolution
  return {
    memory: show(general?.memory_mb ? gigabytes(general.memory_mb) : undefined),
    args: show(general?.jvm_args ?? undefined),
    env: show(general?.env?.map(({ name }) => name).join(', '), t('options.none')),
    resolution: show(size ? `${size.width} × ${size.height}` : undefined),
    fullscreen: show(typeof general?.fullscreen === 'boolean' ? t(general.fullscreen ? 'state.on' : 'state.off') : undefined, t('state.off')),
    hooks: show(Object.values(general?.hooks ?? {}).filter(Boolean).join(', '), t('options.none')),
  }
})

const text = (event: Event) => (event.target as HTMLInputElement).value
function resize(side: 'width' | 'height', event: Event): void {
  const value = Math.round(Number(text(event)))
  const now = model.value.resolution
  if (now && value > 0) set({ resolution: { ...now, [side]: value } })
}
const hookNames = ['before', 'wrapper', 'after'] as const
function hook(name: keyof Hooks, event: Event): void {
  const now = model.value.hooks
  if (now) set({ hooks: { ...now, [name]: text(event).trim() } })
}
</script>

<template>
  <div class="grid gap-6">
    <template v-if="!part || part === 'java'">
      <OptionRow v-model="memory" :label="t('options.memory')" :help="t('options.memory_help')" :fallback="inherited.memory">
        <div class="flex items-center gap-4">
          <input
            type="range"
            class="flex-1"
            min="512"
            step="256"
            :max="most"
            :value="model.memory_mb"
            :aria-label="t('options.memory')"
            @input="set({ memory_mb: Number(text($event)) })"
          >
          <output class="w-18 text-right font-semibold text-strong tabular-nums">{{ gigabytes(model.memory_mb ?? 0) }}</output>
        </div>
      </OptionRow>
      <OptionRow v-model="args" :label="t('options.args')" :help="t('options.args_help')" :fallback="inherited.args">
        <label class="field">
          <input
            :value="model.jvm_args"
            spellcheck="false"
            placeholder="-XX:+UseZGC"
            :aria-label="t('options.args')"
            @change="set({ jvm_args: text($event).trim() })"
          >
        </label>
      </OptionRow>
      <OptionRow v-model="env" :label="t('options.env')" :help="t('options.env_help')" :fallback="inherited.env">
        <textarea
          class="area"
          rows="3"
          spellcheck="false"
          :value="formatVariables(model.env ?? [])"
          :placeholder="t('options.env_example')"
          :aria-label="t('options.env')"
          @change="set({ env: parseVariables(text($event)) })"
        />
      </OptionRow>
    </template>
    <template v-if="!part || part === 'window'">
      <OptionRow v-model="fullscreen" :label="t('options.fullscreen')" :fallback="inherited.fullscreen">
        <label class="flex items-center gap-2.5">
          <ToggleSwitch
            :model-value="model.fullscreen ?? false"
            :label="t('options.fullscreen')"
            @update:model-value="set({ fullscreen: $event })"
          />
          {{ t(model.fullscreen ? 'state.on' : 'state.off') }}
        </label>
      </OptionRow>
      <OptionRow v-model="resolution" :label="t('options.resolution')" :fallback="inherited.resolution">
        <div class="flex items-center gap-2">
          <label v-for="side in (['width', 'height'] as const)" :key="side" class="field w-32">
            <input
              type="number"
              min="1"
              max="16384"
              :value="model.resolution?.[side]"
              :aria-label="t(`options.${side}`)"
              @change="resize(side, $event)"
            >
            px
          </label>
        </div>
      </OptionRow>
    </template>
    <OptionRow
      v-if="!part || part === 'hooks'"
      v-model="hooks"
      :label="t('options.hooks')"
      :help="t('options.hooks_help')"
      :fallback="inherited.hooks"
    >
      <div class="grid gap-3">
        <label v-for="name in hookNames" :key="name" class="grid gap-1">
          <span>{{ t(`options.hook.${name}`) }}</span>
          <span class="field">
            <input spellcheck="false" :value="model.hooks?.[name]" @change="hook(name, $event)">
          </span>
        </label>
      </div>
    </OptionRow>
  </div>
</template>

<style scoped>
.area {
  width: 100%;
  resize: vertical;
  border-radius: var(--r-area);
  padding: 10px 14px;
  background: var(--plain);
  box-shadow: inset 0 0 0 1px var(--plain-line);
  color: var(--text-strong);
  user-select: text;
}
</style>
