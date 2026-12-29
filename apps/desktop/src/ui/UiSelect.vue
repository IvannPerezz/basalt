<script setup lang="ts" generic="T extends string">
import { Check, ChevronDown } from '@lucide/vue'
import { computed } from 'vue'

import UiButton from './UiButton.vue'
import UiMenu, { type MenuItem } from './UiMenu.vue'

/** Choice between a few options, in a menu. */
const { options, prefix = '' } = defineProps<{
  options: readonly { value: T; label: string }[]
  label: string
  /** Text before the choice, such as "Order: ". */
  prefix?: string
}>()
const model = defineModel<T>({ required: true })

const current = computed(() => options.find(({ value }) => value === model.value)?.label ?? '')
const items = computed<MenuItem[]>(() =>
  options.map(({ value, label }) => ({
    label,
    ...(value === model.value && { icon: Check }),
    action: () => (model.value = value),
  })),
)
</script>

<template>
  <UiMenu v-slot="{ toggle, attrs }" :items :label>
    <UiButton v-bind="attrs" :aria-label="`${label}: ${current}`" @click="toggle">
      <span class="max-w-52 truncate">{{ prefix }}{{ current }}</span> <ChevronDown />
    </UiButton>
  </UiMenu>
</template>
