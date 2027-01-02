<script setup lang="ts">
/** Name and explanation of a setting, with its control on the right. */
defineProps<{ label: string; help?: string }>()
</script>

<template>
  <div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
    <div class="min-w-48 flex-1">
      <h2 class="text-base font-semibold">{{ label }}</h2>
      <p v-if="help" class="wrap-anywhere text-soft">{{ help }}</p>
    </div>
    <slot />
  </div>
</template>
