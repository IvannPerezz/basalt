<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useApp } from '../stores/app'
import JavaPath from './JavaPath.vue'

const { t } = useI18n()
const app = useApp()
/** The ones that Mojang asks for in some version of the game. */
const majors = [25, 21, 17, 16, 8]
const paths = computed(() => app.settings?.java ?? {})

function change(major: number, path: string | null): void {
  const others = Object.entries(paths.value).filter(([key]) => Number(key) !== major)
  const java = Object.fromEntries(path ? [...others, [major, path]] : others)
  void app.change({ java })
}
</script>

<template>
  <div class="grid gap-5">
    <p>{{ t('java.help') }}</p>
    <div v-for="major in majors" :key="major" class="grid gap-1.5">
      <h2 class="text-base font-semibold">Java {{ major }}</h2>
      <JavaPath
        :major
        :label="`Java ${major}`"
        :model-value="paths[major] ?? null"
        @update:model-value="change(major, $event)"
      />
    </div>
  </div>
</template>
