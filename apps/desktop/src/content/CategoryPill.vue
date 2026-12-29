<script setup lang="ts">
import { useCategoryName } from './categories'
import { categoryIcon } from './categoryIcons'

/** A category of a project, with its icon. */
defineProps<{ name: string }>()
const nameOf = useCategoryName()
</script>

<template>
  <span class="category"><component :is="categoryIcon(name)" :size="12" aria-hidden="true" /> {{ nameOf(name) }}</span>
</template>

<style scoped>
.category {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  font-size: 12px;
  font-weight: 600;
}
</style>
