<script setup lang="ts">
import { Check, ChevronLeft, ChevronRight } from '@lucide/vue'
import { computed, ref, useTemplateRef, watch, type Component } from 'vue'

import { motionOf } from '../motion'
import { useFloating } from './floating'

export interface MenuItem {
  label: string
  icon?: Component
  danger?: boolean
  disabled?: boolean
  /** Draws a line above. */
  separated?: boolean
  /** Marks the current choice. */
  checked?: boolean
  action?: () => void
  /** Replaces the menu with these. */
  items?: readonly MenuItem[]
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

const { id, open, panel, host, mounted, toggle, openAt, change, close } = useFloating()
defineExpose({ openAt })

/** The submenu that is open, by its label because the items can change meanwhile. */
const inside = ref<string>()
const page = useTemplateRef('page')
const parent = computed(() => items.find((item) => item.items && item.label === inside.value))
const shown = computed(() => parent.value?.items ?? items)
watch(open, (isOpen) => {
  if (isOpen) inside.value = undefined
})

async function enter(label?: string): Promise<void> {
  const from = inside.value
  await change(() => (inside.value = label))
  if (page.value) {
    // It enters from the side it is on, like the tabs.
    const motion = motionOf(page.value)
    motion.set({ x: label ? 28 : -28, opacity: 0 })
    void motion.to({ x: 0 }, 'bouncy')
    void motion.to({ opacity: 1 }, 'ui')
  }
  // Coming back, the focus returns to where it was.
  const target = buttons().find((button) => button.dataset.label === from)
  ;(target ?? buttons()[0])?.focus({ preventScroll: true })
}

function choose(item: MenuItem): void {
  if (item.items) {
    void enter(item.label)
    return
  }
  close()
  item.action?.()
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
  const into = shown.value.find((item) => item.items && item.label === list[now]?.dataset.label)
  if (event.key === 'ArrowRight' && into) void enter(into.label)
  else if (event.key === 'ArrowLeft' && parent.value) void enter()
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
        <div ref="page">
          <button
            v-if="parent"
            type="button"
            role="menuitem"
            class="back"
            @click="enter()"
            @pointermove="($event.currentTarget as HTMLElement).focus({ preventScroll: true })"
          >
            <ChevronLeft :size="16" /> {{ parent.label }}
          </button>
          <template v-for="item in shown" :key="item.label">
            <hr v-if="item.separated">
            <button
              type="button"
              :role="item.checked === undefined ? 'menuitem' : 'menuitemradio'"
              :aria-checked="item.checked"
              :aria-haspopup="item.items ? 'menu' : undefined"
              :data-label="item.label"
              :class="{ danger: item.danger }"
              :disabled="item.disabled"
              @click="choose(item)"
              @pointermove="($event.currentTarget as HTMLElement).focus({ preventScroll: true })"
            >
              <component :is="item.icon" v-if="item.icon" :size="16" />
              <span class="truncate">{{ item.label }}</span>
              <Check v-if="item.checked" :size="16" class="end" />
              <ChevronRight v-if="item.items" :size="16" class="end" />
            </button>
          </template>
        </div>
      </div>
    </Teleport>
  </span>
</template>

<style scoped>
.menu {
  position: fixed;
  z-index: 60;
  min-width: 200px;
  max-width: 280px;
  max-height: calc(100vh - 16px);
  overflow: hidden auto;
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
.menu button.back {
  color: var(--text-soft);
}
.end {
  flex: none;
  margin-left: auto;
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
