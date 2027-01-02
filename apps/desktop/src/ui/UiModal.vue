<script setup lang="ts">
import { X } from '@lucide/vue'
import { nextTick, toRef, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { motionFeel, motionOf, usePresence } from '../motion'
import UiButton from './UiButton.vue'

const { origin = null } = defineProps<{
  title: string
  /** Element it grows from, such as the "+" button. By default, its own center. */
  origin?: HTMLElement | null
  wide?: boolean
  /** As large as the window allows, for pictures. */
  full?: boolean
  /** With its own height, for what has sections. The content decides what scrolls. */
  large?: boolean
  /** With `large`, for what also has a long list. */
  tall?: boolean
  /** With `large`, for the settings of the app. */
  huge?: boolean
  /** What is behind is blurred, not only darker. */
  blur?: boolean
}>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()

const id = useId()
const dialog = useTemplateRef('dialog')
const scrim = useTemplateRef('scrim')
const panel = useTemplateRef('panel')

const mounted = usePresence(
  toRef(open),
  panel,
  () =>
    motionFeel() === 'soft'
      ? { scale: origin ? 0.4 : 0.94, y: 0, opacity: 0 }
      : { scale: 1, y: 14, opacity: 0 },
  (element) => {
    if (!origin) return
    const [from, to] = [origin.getBoundingClientRect(), element.getBoundingClientRect()]
    const x = from.left + from.width / 2 - to.left
    const y = from.top + from.height / 2 - to.top
    element.style.transformOrigin = `${x}px ${y}px`
  },
)

let opener: Element | null = null
watch(
  open,
  async (isOpen) => {
    await nextTick()
    if (!scrim.value) return
    // It keeps the focus inside.
    if (isOpen && !dialog.value?.open) {
      opener = document.activeElement
      dialog.value?.showModal()
      motionOf(scrim.value).set({ opacity: 0 })
    }
    void motionOf(scrim.value).to({ opacity: isOpen ? 1 : 0 }, isOpen ? 'ui' : 'exit')
  },
  { immediate: true },
)
// Removing a dialog loses the focus, so it goes back to the opener.
watch(
  mounted,
  (still) => {
    if (!still && document.activeElement === document.body && opener instanceof HTMLElement) opener.focus()
  },
  { flush: 'post' },
)
</script>

<template>
  <Teleport to="body">
    <dialog
      v-if="mounted"
      ref="dialog"
      class="dialog"
      :class="{ leaving: !open }"
      :aria-labelledby="id"
      @cancel.prevent="open = false"
    >
      <div ref="scrim" class="scrim" :class="{ blur }" @click="open = false" />
      <section ref="panel" class="panel glass" :class="{ wide, full, large: large || huge, tall, huge }">
        <header class="mb-4 flex items-center justify-between gap-4">
          <h2 :id class="min-w-0 text-xl"><slot name="title">{{ title }}</slot></h2>
          <UiButton icon variant="quiet" :aria-label="t('window.close')" @click="open = false">
            <X />
          </UiButton>
        </header>
        <slot />
        <footer v-if="$slots.actions" class="mt-6 flex justify-end gap-2">
          <slot name="actions" />
        </footer>
      </section>
      <slot name="over" />
    </dialog>
  </Teleport>
</template>

<style scoped>
.dialog {
  position: fixed;
  inset: 0;
  display: grid;
  width: 100vw;
  max-width: none;
  height: 100vh;
  max-height: none;
  place-items: center;
  background: none;
  color: inherit;
}
/* The page can already be used while the dialog leaves. */
.dialog.leaving {
  pointer-events: none;
}
.dialog::backdrop {
  background: none;
}
.scrim {
  position: absolute;
  inset: 0;
  background: var(--scrim);
}
.scrim.blur {
  backdrop-filter: blur(18px);
}
:global([data-performance='true'] .scrim.blur) {
  backdrop-filter: none;
}
.panel {
  /* The scrim already darkens what is behind. */
  --glass-dim: 1;
  position: relative;
  width: min(520px, calc(100vw - 48px));
  max-height: calc(100vh - 96px);
  overflow: auto;
  border-radius: var(--r-panel);
  padding: 20px;
}
.panel.wide {
  width: min(760px, calc(100vw - 48px));
}
.panel.large {
  display: flex;
  width: min(780px, calc(100vw - 48px));
  height: min(450px, calc(100vh - 96px));
  flex-direction: column;
  overflow: hidden;
}
.panel.large.tall {
  width: min(840px, calc(100vw - 48px));
  height: min(640px, calc(100vh - 96px));
}
.panel.large.huge {
  width: min(1000px, calc(100vw - 48px));
  height: min(720px, calc(100vh - 96px));
}
.panel.full {
  width: min(1400px, calc(100vw - 48px));
}
</style>
