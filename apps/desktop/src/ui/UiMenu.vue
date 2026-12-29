<script setup lang="ts">
import type { Component } from 'vue'

import { useFloating } from './floating'

export interface MenuItem {
  label: string
  icon?: Component
  danger?: boolean
  disabled?: boolean
  /** Draws a line above. */
  separated?: boolean
  action: () => void
}

/** Menu that grows from the button that opens it, or from the pointer. The slot is that button. */
const { items } = defineProps<{ items: readonly MenuItem[]; label: string }>()
defineSlots<{
  default?: (props: {
    open: boolean
    toggle: () => void
    attrs: Record<string, unknown>
  }) => unknown
}>()

const { id, open, panel, host, mounted, toggle, openAt, close } = useFloating()
defineExpose({ openAt })

function choose(item: MenuItem): void {
  close()
  item.action()
}

function buttons(): HTMLButtonElement[] {
  return [...(panel.value?.querySelectorAll('button') ?? [])].filter((button) => !button.disabled)
}

function keys(event: KeyboardEvent): void {
  if (event.key === 'Escape' || event.key === 'Tab') {
    // A dialog behind must stay open.
    event.preventDefault()
    event.stopPropagation()
    close()
    return
  }
  const list = buttons()
  const now = list.indexOf(document.activeElement as HTMLButtonElement)
  const next = { ArrowDown: now + 1, ArrowUp: now - 1, Home: 0, End: list.length - 1 }[event.key]
  if (next === undefined) return
  event.preventDefault()
  list[(next + list.length) % list.length]?.focus()
}
</script>

<template>
  <span ref="anchor" class="contents">
    <slot
      :open
      :toggle
      :attrs="{ 'aria-haspopup': 'menu', 'aria-expanded': open, 'aria-controls': open ? id : undefined }"
    />
    <Teleport :to="host">
      <div
        v-if="mounted"
        :id
        ref="panel"
        role="menu"
        tabindex="-1"
        class="menu glass"
        :aria-label="label"
        :inert="!open"
        @keydown="keys"
      >
        <template v-for="item in items" :key="item.label">
          <hr v-if="item.separated">
          <button
            type="button"
            role="menuitem"
            :class="{ danger: item.danger }"
            :disabled="item.disabled"
            @click="choose(item)"
            @pointermove="($event.currentTarget as HTMLElement).focus({ preventScroll: true })"
          >
            <component :is="item.icon" v-if="item.icon" :size="16" />
            {{ item.label }}
          </button>
        </template>
      </div>
    </Teleport>
  </span>
</template>

<style scoped>
.menu {
  position: fixed;
  z-index: 60;
  min-width: 200px;
  border-radius: var(--r-menu);
  padding: 5px;
  outline: none;
}
.menu button {
  display: flex;
  width: 100%;
  height: 34px;
  align-items: center;
  gap: 10px;
  /* Outer radius minus the padding. */
  border-radius: var(--r-item);
  padding: 0 10px;
  color: var(--text-strong);
  font-weight: 500;
  outline: none;
}
.menu button:focus {
  background: var(--plain-hover);
}
.menu button.danger {
  color: var(--danger-text);
}
.menu button:disabled {
  opacity: 0.45;
}
hr {
  margin: 5px 10px;
  border-color: var(--glass-line);
}
</style>
