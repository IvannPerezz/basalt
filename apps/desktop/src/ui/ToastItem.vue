<script setup lang="ts">
import { CircleAlert, CircleCheck, Info, X } from '@lucide/vue'
import { onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { usePresence } from '../motion'
import type { Toast } from './toasts'

const { toast } = defineProps<{ toast: Toast }>()
const emit = defineEmits<{ gone: [] }>()
const { t } = useI18n()

const open = ref(true)
const element = useTemplateRef('element')
const mounted = usePresence(open, element, () => ({ scale: 0.9, y: 24, opacity: 0 }))
watch(mounted, (is) => {
  if (!is) emit('gone')
})

const icons = { info: Info, success: CircleCheck, error: CircleAlert }
let timer: ReturnType<typeof setTimeout> | undefined
const wait = () => {
  if (toast.kind !== 'error') timer = setTimeout(() => (open.value = false), 5000)
}
const hold = () => clearTimeout(timer)
function act(): void {
  toast.action?.run()
  open.value = false
}
onMounted(wait)
onBeforeUnmount(hold)
</script>

<template>
  <!-- The outer box is moved by the list and the inner one by its own entrance. -->
  <div>
    <div
      v-if="mounted"
      ref="element"
      class="toast glass"
      :class="toast.kind"
      :role="toast.kind === 'error' ? 'alert' : 'status'"
      @pointerenter="hold"
      @pointerleave="wait"
    >
      <component :is="icons[toast.kind]" :size="18" class="mark" />
      <span>{{ toast.text }}</span>
      <button v-if="toast.action" type="button" class="action" @click="act">
        {{ toast.action.label }}
      </button>
      <button type="button" class="close" :aria-label="t('window.close')" @click="open = false">
        <X :size="16" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.toast {
  display: flex;
  min-height: 44px;
  align-items: center;
  gap: 10px;
  border-radius: var(--r-pill);
  padding: 8px 10px 8px 16px;
  color: var(--text-strong);
  font-weight: 500;
  pointer-events: auto;
}
.mark {
  flex: none;
  color: var(--accent-text);
}
.success .mark {
  color: var(--good-text);
}
.error .mark {
  color: var(--danger-text);
}
.toast .close {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border-radius: 50%;
}
.toast button:hover {
  background: var(--plain-hover);
}
.toast .action {
  border-radius: var(--r-pill);
  padding: 4px 10px;
  color: var(--accent-text);
  font-weight: 700;
  white-space: nowrap;
}

:global([data-design='basalt'] .toast) {
  border-radius: var(--r-card);
}
</style>
