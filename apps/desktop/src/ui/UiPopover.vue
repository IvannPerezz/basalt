<script setup lang="ts">
import { useFloating } from './floating'

/** Small panel that grows from the button that opens it. */
const { fit = false } = defineProps<{
  label: string
  /** As wide as its button. */
  fit?: boolean
}>()
defineSlots<{
  default: (props: { open: boolean; toggle: () => void; attrs: Record<string, unknown> }) => unknown
  panel: (props: { close: () => void }) => unknown
}>()

const { id, open, host, mounted, toggle, close } = useFloating(fit)

function escape(event: KeyboardEvent): void {
  event.preventDefault()
  event.stopPropagation()
  close()
}
</script>

<template>
  <span ref="anchor" class="contents">
    <slot
      :open
      :toggle
      :attrs="{ 'aria-haspopup': 'dialog', 'aria-expanded': open, 'aria-controls': open ? id : undefined }"
    />
    <Teleport :to="host">
      <div
        v-if="mounted"
        :id
        ref="panel"
        role="dialog"
        tabindex="-1"
        class="popover glass"
        :aria-label="label"
        :inert="!open"
        @keydown.esc="escape"
      >
        <slot name="panel" :close="() => close()" />
      </div>
    </Teleport>
  </span>
</template>

<style scoped>
.popover {
  position: fixed;
  z-index: 60;
  width: 320px;
  max-height: 420px;
  overflow-y: auto;
  border-radius: var(--r-menu);
  padding: 12px;
  outline: none;
}
</style>
