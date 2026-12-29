<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'

/**
 * Window buttons of BitChord (GPL-3.0-only, same author). Its drawing and states are fixed: no
 * springs, no scale and no translucent material here.
 */
defineProps<{ look: 'mac' | 'windows'; focused: boolean; maximized: boolean }>()
const emit = defineEmits<{ minimize: []; toggleMaximize: []; close: [] }>()
const { t } = useI18n()

// After minimizing, the page still believes the pointer is over the buttons until it moves.
const stale = ref(false)
const refresh = () => {
  stale.value = false
}
function minimize(): void {
  stale.value = true
  addEventListener('pointermove', refresh, { once: true })
  emit('minimize')
}
onBeforeUnmount(() => removeEventListener('pointermove', refresh))
</script>

<template>
  <div v-if="look === 'mac'" class="traffic" :class="{ idle: !focused, stale }">
    <button class="min" :aria-label="t('window.minimize')" @click="minimize">
      <svg viewBox="0 0 13 13"><path d="M3.5 6.5h6" /></svg>
    </button>
    <button
      class="max"
      :aria-label="t(maximized ? 'window.restore' : 'window.maximize')"
      @click="emit('toggleMaximize')"
    >
      <svg viewBox="0 0 13 13"><path class="fill" d="M3.6 8.2V3.6h4.6zM9.4 4.8v4.6H4.8z" /></svg>
    </button>
    <button class="close" :aria-label="t('window.close')" @click="emit('close')">
      <svg viewBox="0 0 13 13"><path d="M4.4 4.4L8.6 8.6M8.6 4.4L4.4 8.6" /></svg>
    </button>
  </div>
  <div v-else class="native" :class="{ idle: !focused, stale }">
    <button :aria-label="t('window.minimize')" @click="minimize">
      <svg viewBox="0 0 10 10"><path d="M0 5.5h10" /></svg>
    </button>
    <button
      :aria-label="t(maximized ? 'window.restore' : 'window.maximize')"
      @click="emit('toggleMaximize')"
    >
      <svg viewBox="0 0 10 10">
        <path v-if="maximized" d="M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" />
        <path v-else d="M.5 .5h9v9h-9z" />
      </svg>
    </button>
    <button class="close" :aria-label="t('window.close')" @click="emit('close')">
      <svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" /></svg>
    </button>
  </div>
</template>

<style scoped>
.traffic {
  display: flex;
  flex: none;
  gap: 8px;
  margin: 0 24px 0 6px;
}
.traffic button {
  position: relative;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: var(--color);
  box-shadow: inset 0 0 0 0.5px rgba(0, 0, 0, 0.2);
  transition:
    background-color 0.16s ease,
    filter 0.12s;
}
/* Bigger area to click. It reaches the one of the next button without covering it. */
.traffic button::before {
  content: '';
  position: absolute;
  inset: -10px -4px;
}
.traffic .min {
  --color: #febc2e;
  --ink: rgba(88, 65, 16, 0.69);
}
.traffic .max {
  --color: #28c840;
  --ink: rgba(14, 70, 22, 0.69);
}
.traffic .close {
  --color: #ff5f57;
  --ink: rgba(89, 33, 30, 0.69);
}
.traffic svg {
  position: absolute;
  inset: 0;
  width: 13px;
  height: 13px;
  opacity: 0;
  fill: none;
  stroke: var(--ink);
  stroke-width: 1.25;
  stroke-linecap: round;
  transition: opacity 0.12s ease;
}
.traffic .fill {
  fill: var(--ink);
  stroke: none;
}
.traffic:hover:not(.stale) svg,
.traffic button:focus-visible svg {
  opacity: 1;
}
.traffic button:active {
  filter: brightness(0.8);
}
.traffic.idle:not(:hover) button,
.traffic.idle.stale button {
  background: var(--window-idle);
}

.native {
  display: flex;
  flex: none;
  align-self: stretch;
}
.native button {
  display: grid;
  width: 46px;
  place-items: center;
  color: var(--text-strong);
  transition: background-color 0.12s;
}
.native.idle button {
  color: var(--text-soft);
}
.native svg {
  width: 10px;
  height: 10px;
  overflow: visible;
  fill: none;
  stroke: currentColor;
}
.native:not(.stale) button:hover {
  background: var(--plain-hover);
  color: var(--text-strong);
}
.native:not(.stale) .close:hover {
  background: #c42b1c;
  color: #fff;
}
.native button:active {
  opacity: 0.8;
}
.native button:focus-visible {
  outline-offset: -3px;
}
</style>
