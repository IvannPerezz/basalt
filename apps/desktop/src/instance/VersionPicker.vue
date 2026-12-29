<script setup lang="ts">
import { ChevronDown } from '@lucide/vue'
import { computed } from 'vue'

import SkeletonBox from '../ui/SkeletonBox.vue'
import UiPopover from '../ui/UiPopover.vue'
import PickList, { type Choice } from './PickList.vue'

/** The chosen version in a pill. It opens the whole list, with its search. */
const { choices, loading = false } = defineProps<{
  choices: readonly Choice[]
  label: string
  loading?: boolean
  empty: string
}>()
defineSlots<{ default?: () => unknown }>()
const model = defineModel<string>({ required: true })
const tag = computed(() => choices.find(({ value }) => value === model.value)?.tags?.[0])
</script>

<template>
  <UiPopover :label fit>
    <template #default="{ toggle, attrs }">
      <button type="button" class="field w-full" v-bind="attrs" :aria-busy="loading" @click="toggle">
        <span class="font-semibold">{{ label }}</span>
        <SkeletonBox v-if="loading" class="ml-auto h-4 w-24" />
        <span v-else class="ml-auto flex min-w-0 items-center gap-2 text-strong">
          <span v-if="tag" class="text-xs font-semibold" :class="tag.good ? 'text-(--good-text)' : 'text-soft'">
            {{ tag.text }}
          </span>
          <span class="truncate font-semibold tabular-nums">{{ model || empty }}</span>
        </span>
        <ChevronDown :size="16" class="flex-none" />
      </button>
    </template>
    <template #panel="{ close }">
      <PickList v-model="model" :choices :label :loading :empty @picked="close" />
      <slot />
    </template>
  </UiPopover>
</template>
