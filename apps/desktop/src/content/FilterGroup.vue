<script lang="ts">
import { reactive } from 'vue'

/** Closed groups stay closed while the app is open. */
const closed = reactive(new Set<string>())
</script>

<script setup lang="ts">
import { ChevronDown } from '@lucide/vue'
import { computed, useId } from 'vue'

import CollapseBox from '../ui/CollapseBox.vue'

/** A list of filters that can be folded. `count` is how many of them are on. */
const { name } = defineProps<{ name: string; title: string; count: number }>()
const id = useId()
const open = computed(() => !closed.has(name))
const toggle = () => (open.value ? closed.add(name) : closed.delete(name))
</script>

<template>
  <section class="group">
    <h2>
      <button type="button" class="title" :aria-expanded="open" :aria-controls="id" @click="toggle">
        {{ title }}
        <span v-if="count" class="count">{{ count }}</span>
        <ChevronDown :size="16" class="arrow" :class="{ open }" aria-hidden="true" />
      </button>
    </h2>
    <div :id>
      <CollapseBox :open><div class="px-2 pb-2.5"><slot /></div></CollapseBox>
    </div>
  </section>
</template>

<style scoped>
.group {
  border-radius: var(--r-card);
  background: var(--surface-3);
}
/* Inside the small panel there is a card already. */
:global(.popover .group) {
  background: var(--plain);
}
.title {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 8px;
  border-radius: var(--r-card);
  padding: 11px 16px;
  color: var(--text-strong);
  font-size: 14px;
  font-weight: 700;
}
.count {
  border-radius: var(--r-pill);
  padding: 0 7px;
  background: color-mix(in srgb, var(--accent) 20%, transparent);
  color: var(--accent-text);
  font-size: 12px;
}
.arrow {
  margin-left: auto;
  color: var(--text-soft);
  transition: transform 0.2s;
}
.arrow.open {
  transform: rotate(180deg);
}
</style>
