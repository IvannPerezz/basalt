<script setup lang="ts">
import { UserRound } from '@lucide/vue'

import { useAccounts } from '../stores/accounts'

const { size = 32 } = defineProps<{ id?: string | undefined; size?: number }>()
const accounts = useAccounts()
</script>

<template>
  <span class="face" :style="{ width: `${size}px`, height: `${size}px` }">
    <img v-if="id && accounts.faces.get(id)" :src="accounts.faces.get(id)" alt="" draggable="false">
    <UserRound v-else :size="size * 0.6" />
  </span>
</template>

<style scoped>
.face {
  display: grid;
  flex: none;
  place-items: center;
  overflow: hidden;
  border-radius: 22%;
  background: var(--surface-5);
  color: var(--text-strong);
}
img {
  width: 100%;
  height: 100%;
  image-rendering: pixelated;
}
</style>
