<script setup lang="ts">
import type { ContentItem } from '../ipc/bindings'
import ProjectIcon from './ProjectIcon.vue'

/** A file of an instance or of a server. The slot is for its marks and what can be done. */
defineProps<{ item: ContentItem; chosen?: boolean }>()
</script>

<template>
  <div class="file" :class="{ off: !item.enabled, on: chosen }">
    <ProjectIcon :url="item.icon_url" :size="38" class="fade" />
    <div class="fade min-w-0 flex-1">
      <p class="truncate font-semibold text-strong">{{ item.title }}</p>
      <p class="truncate text-xs text-soft">
        <template v-if="item.world">{{ item.world }} · </template>
        <template v-if="item.version">{{ item.version }} · </template>{{ item.file }}
      </p>
    </div>
    <slot />
  </div>
</template>

<style scoped>
.file {
  display: flex;
  height: 58px;
  align-items: center;
  gap: 12px;
  padding: 0 14px;
}
.file:hover {
  background: var(--plain);
}
.file.on {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
.file.off .fade {
  opacity: 0.5;
}
</style>
