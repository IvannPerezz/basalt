<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, useId, useTemplateRef, watch, type Component } from 'vue'

import { motionFeel, usePresence } from '../motion'

export interface MenuItem {
  label: string
  icon?: Component
  danger?: boolean
  disabled?: boolean
  /** Draws a line above. */
  separated?: boolean
  action: () => void
}

/** Menu that grows from the button that opens it. The slot is that button. */
const { items } = defineProps<{ items: readonly MenuItem[]; label: string }>()
defineSlots<{
  default: (props: {
    open: boolean
    toggle: () => void
    attrs: Record<string, unknown>
  }) => unknown
}>()

const id = useId()
const open = ref(false)
const anchor = useTemplateRef('anchor')
const menu = useTemplateRef('menu')
/** A dialog covers the rest of the page, so its menus have to be inside it. */
const host = ref<HTMLElement>(document.body)

const mounted = usePresence(open, menu, hidden, place)

function hidden() {
  return motionFeel() === 'soft' ? { scale: 0.92, y: 0, opacity: 0 } : { scale: 1, y: -6, opacity: 0 }
}

function trigger(): HTMLElement | null {
  return anchor.value?.querySelector('button') ?? null
}

function place(element: HTMLElement): void {
  const from = trigger()?.getBoundingClientRect()
  if (!from) return
  const [width, height] = [element.offsetWidth, element.offsetHeight]
  const margin = 8
  const above = from.bottom + 6 + height > innerHeight - margin && from.top > height + margin
  const top = above ? from.top - height - 6 : from.bottom + 6
  const wanted = from.left + width > innerWidth - margin ? from.right - width : from.left
  const left = Math.max(margin, wanted)
  element.style.left = `${left}px`
  element.style.top = `${top}px`
  const x = from.left + from.width / 2 - left
  element.style.transformOrigin = `${x}px ${above ? height : 0}px`
}

function toggle(): void {
  host.value = anchor.value?.closest('dialog') ?? document.body
  open.value = !open.value
}

function close(focus = true): void {
  open.value = false
  if (focus) trigger()?.focus()
}

function choose(item: MenuItem): void {
  close()
  item.action()
}

function buttons(): HTMLButtonElement[] {
  return [...(menu.value?.querySelectorAll('button') ?? [])].filter((button) => !button.disabled)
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

function outside(event: Event): void {
  const target = event.target as Node
  if (!menu.value?.contains(target) && !anchor.value?.contains(target)) close(false)
}
const dismiss = () => close(false)

function listen(on: boolean): void {
  const change = on ? addEventListener : removeEventListener
  change('pointerdown', outside, true)
  change('scroll', dismiss, true)
  change('resize', dismiss)
}
watch(open, async (isOpen) => {
  listen(isOpen)
  if (!isOpen) return
  await nextTick()
  menu.value?.focus()
})
onBeforeUnmount(() => listen(false))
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
        ref="menu"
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
