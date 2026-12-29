<script setup lang="ts">
import { FlipGroup } from '../motion'
import ToastItem from './ToastItem.vue'
import { dismiss, toasts } from './toasts'
</script>

<template>
  <div class="pointer-events-none fixed right-5 bottom-5 z-50">
    <FlipGroup anchor="end" class="flex flex-col items-end gap-2">
      <ToastItem v-for="toast in toasts" :key="toast.id" :toast @gone="dismiss(toast.id)" />
    </FlipGroup>
  </div>
</template>
