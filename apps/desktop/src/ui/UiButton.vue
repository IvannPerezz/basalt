<script setup lang="ts">
import { LoaderCircle } from '@lucide/vue'

import { vPress } from '../motion'

const { variant = 'plain', loading = false, disabled = false } = defineProps<{
  variant?: 'primary' | 'plain' | 'quiet' | 'danger'
  /** Only an icon. It needs an `aria-label`. */
  icon?: boolean
  loading?: boolean
  disabled?: boolean
}>()
</script>

<template>
  <button
    v-press
    type="button"
    class="button"
    :class="[variant, { icon }]"
    :disabled="disabled || loading"
    :aria-busy="loading"
  >
    <LoaderCircle v-if="loading" class="animate-spin" />
    <slot v-if="!(loading && icon)" />
  </button>
</template>

<style scoped>
.button {
  display: inline-flex;
  height: 36px;
  flex: none;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border-radius: var(--r-pill);
  padding: 0 16px;
  color: var(--text-strong);
  font-weight: 600;
  white-space: nowrap;
  transition:
    background-color 0.15s,
    filter 0.15s,
    opacity 0.15s;
}
.button.icon {
  width: 36px;
  padding: 0;
}
.button :deep(svg) {
  width: 18px;
  height: 18px;
}
.button:disabled {
  opacity: 0.45;
}
.primary {
  background: var(--slab);
  color: var(--on-accent);
}
.danger {
  background: var(--danger);
  color: #fff;
}
.primary:hover:enabled,
.danger:hover:enabled {
  filter: brightness(1.1);
}
.plain {
  background: var(--plain);
  box-shadow: inset 0 0 0 1px var(--plain-line);
}
.plain:hover:enabled,
.quiet:hover:enabled,
.button[aria-expanded='true']:not(.primary, .danger) {
  background: var(--plain-hover);
}

/* Basalt: filled blocks without outline. */
:global([data-design='basalt'] .button) {
  border-radius: var(--r-button);
}
:global([data-design='basalt'] .button.plain) {
  background: var(--surface-4);
  box-shadow: none;
}
:global([data-design='basalt'] .button.plain:hover:enabled) {
  background: var(--surface-5);
}
:global([data-design='basalt'] .glass .button.plain) {
  background: var(--plain-hover);
}
:global([data-design='basalt'] .glass .button.plain:hover:enabled) {
  background: color-mix(in srgb, var(--text-strong) 22%, transparent);
}
:global([data-design='basalt'] .button.primary) {
  font-weight: 700;
}
</style>
