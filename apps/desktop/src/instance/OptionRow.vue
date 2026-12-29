<script setup lang="ts">
import ToggleSwitch from '../ui/ToggleSwitch.vue'

/** An option that uses another value until it is customized. */
defineProps<{ label: string; help?: string; fallback: string }>()
const custom = defineModel<boolean>({ required: true })
</script>

<template>
  <div class="grid gap-2">
    <div class="flex items-center gap-4">
      <div class="min-w-0 flex-1">
        <h3 class="text-base font-semibold">{{ label }}</h3>
        <p v-if="help" class="text-soft">{{ help }}</p>
      </div>
      <span v-if="!custom" class="max-w-56 truncate text-soft">{{ fallback }}</span>
      <ToggleSwitch v-model="custom" :label />
    </div>
    <div v-if="custom"><slot /></div>
  </div>
</template>
