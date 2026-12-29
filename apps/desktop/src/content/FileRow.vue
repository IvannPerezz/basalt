<script setup lang="ts">
import type { ContentItem } from '../ipc/bindings'
import ProjectIcon from './ProjectIcon.vue'

/** A file of an instance or of a server. The slot is for its marks and what can be done. In a grid it is a row of two cells. */
defineProps<{ item: ContentItem; chosen?: boolean; grid?: boolean }>()
</script>

<template>
  <div class="file" :role="grid ? 'row' : undefined" :class="{ off: !item.enabled, on: chosen }">
    <div class="cell min-w-0 flex-1" :role="grid ? 'gridcell' : undefined">
      <ProjectIcon :url="item.icon_url" :size="38" class="icon" />
      <div class="min-w-0 flex-1">
        <p class="name truncate font-semibold text-strong">{{ item.title }}</p>
        <p class="truncate text-xs text-soft">
          <template v-if="item.world">{{ item.world }} · </template>
          <template v-if="item.version">{{ item.version }} · </template>{{ item.file }}
        </p>
      </div>
    </div>
    <div class="cell" :role="grid ? 'gridcell' : undefined"><slot /></div>
  </div>
</template>

<style scoped>
.file,
.cell {
  display: flex;
  align-items: center;
  gap: 12px;
}
.file {
  height: 58px;
  padding: 0 14px;
}
.file:hover {
  background: var(--plain);
}
.file.on {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
/* The text keeps its contrast: it is still there to be read. */
.file.off .icon {
  opacity: 0.5;
}
.file.off .name {
  color: var(--text-soft);
}
</style>
