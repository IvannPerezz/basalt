<script setup lang="ts">
import { Check, Download, Heart } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { RouteLocationRaw } from 'vue-router'

import { useFormat } from '../format'
import type { Hit } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import { useCategoryName } from './categories'
import { isLoader } from './kinds'
import ProjectIcon from './ProjectIcon.vue'

const { hit, to, installed = false, from = undefined } = defineProps<{
  hit: Hit
  to: RouteLocationRaw
  installed?: boolean
  /** Name of its source, if there are several. */
  from?: string | undefined
  layout: 'rows' | 'tiles'
}>()
const emit = defineEmits<{ install: [] }>()
const { t } = useI18n()
const { compact, since } = useFormat()
const nameOf = useCategoryName()
const categories = computed(() => hit.categories.filter((name) => !isLoader(name)).slice(0, 3))
</script>

<template>
  <article class="hit" :class="layout">
    <ProjectIcon :url="hit.icon_url" :size="layout === 'rows' ? 64 : 52" />
    <div class="min-w-0 flex-1">
      <h2 class="truncate text-base">
        <RouterLink :to class="cover" draggable="false">{{ hit.title }}</RouterLink>
        <span class="ml-2 text-xs font-medium tracking-normal text-soft">{{ hit.author }}</span>
      </h2>
      <p class="about">{{ hit.description }}</p>
      <ul class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-soft">
        <li class="flex items-center gap-1" :title="t('discover.downloads')">
          <Download :size="13" /> {{ compact(hit.downloads) }}
        </li>
        <li class="flex items-center gap-1" :title="t('discover.follows')">
          <Heart :size="13" /> {{ compact(hit.follows) }}
        </li>
        <li>{{ since(hit.updated) }}</li>
        <li v-if="from" class="category from">{{ from }}</li>
        <li v-for="one in categories" :key="one" class="category">{{ nameOf(one) }}</li>
      </ul>
    </div>
    <span v-if="installed" class="flex flex-none items-center gap-1.5 self-center font-semibold text-(--good-text)">
      <Check :size="16" /> {{ t('content.installed') }}
    </span>
    <UiButton v-else class="over self-center" :aria-label="t('content.install_title', { name: hit.title })" @click="emit('install')">
      <Download /> {{ t('play.install') }}
    </UiButton>
  </article>
</template>

<style scoped>
.hit {
  position: relative;
  display: flex;
  min-width: 0;
  gap: 14px;
  border-radius: var(--r-card);
  padding: 14px;
  background: var(--surface-3);
  transition: background-color 0.15s;
}
.hit:hover {
  background: var(--surface-4);
}
.hit.tiles {
  flex-wrap: wrap;
}
.hit.tiles .over {
  width: 100%;
}
.hit.tiles > div {
  min-width: 160px;
}
/* The whole card opens the project, except the button. */
.cover::after {
  position: absolute;
  border-radius: inherit;
  content: '';
  inset: 0;
}
.cover:focus-visible {
  outline: none;
}
.hit:has(.cover:focus-visible) {
  outline: 2px solid var(--accent-text);
  outline-offset: 2px;
}
.over {
  z-index: 1;
}
.about {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}
.category {
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  font-weight: 600;
}
.from {
  color: var(--text-strong);
}
</style>
