<script setup lang="ts">
import { Minus, Plus, RefreshCw } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { PackItem } from '../ipc/bindings'
import VirtualList from '../ui/VirtualList.vue'
import ProjectIcon from './ProjectIcon.vue'

/** What a modpack brings. Big ones have hundreds, so only the visible rows exist. */
const { items } = defineProps<{ items: readonly PackItem[] }>()
const { t } = useI18n()

const ROW = 44
const marks = { add: Plus, update: RefreshCw, remove: Minus }
const about = ({ from, to }: PackItem) => (from && to ? `${from} → ${to}` : (to ?? from ?? ''))
const height = computed(() => `${Math.min(items.length * ROW, 264)}px`)
</script>

<template>
  <VirtualList v-slot="{ item }" :items :row="ROW" class="list" :style="{ height }" tabindex="0" :aria-label="t('pack.content')">
    <div class="row">
      <ProjectIcon :url="item.icon_url" :size="30" />
      <span class="min-w-0 flex-1 truncate font-semibold text-strong">{{ item.title }}</span>
      <span class="max-w-[45%] truncate text-xs text-soft tabular-nums">{{ about(item) }}</span>
      <component :is="marks[item.action]" :size="15" class="flex-none" :class="item.action" :aria-label="t(`pack.action.${item.action}`)" />
    </div>
  </VirtualList>
</template>

<style scoped>
.list {
  border-radius: var(--r-area);
  background: var(--plain);
}
.list :deep(> div),
.list :deep(> div > div) {
  min-width: 0;
}
.row {
  display: flex;
  height: 44px;
  align-items: center;
  gap: 10px;
  padding: 0 14px 0 10px;
}
.add {
  color: var(--good-text);
}
.update {
  color: var(--text-soft);
}
.remove {
  color: var(--danger-text);
}
</style>
