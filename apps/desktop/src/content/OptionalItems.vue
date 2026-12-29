<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import type { InstallPlan } from '../ipc/bindings'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import ProjectIcon from './ProjectIcon.vue'

/** Projects that go well with what will be installed. The model has the chosen ones. */
const { items } = defineProps<{ items: InstallPlan['optional'] }>()
const chosen = defineModel<string[]>({ required: true })
const { t } = useI18n()

function choose(project: string, on: boolean): void {
  chosen.value = on ? [...chosen.value, project] : chosen.value.filter((one) => one !== project)
}
</script>

<template>
  <section v-if="items.length">
    <h3 class="mb-1 text-sm">{{ t('plan.optional') }}</h3>
    <label v-for="{ project } in items" :key="project.id" class="flex items-center gap-3 py-1.5">
      <ProjectIcon :url="project.icon_url" :size="30" />
      <span class="min-w-0 flex-1 truncate font-semibold text-strong">{{ project.title }}</span>
      <ToggleSwitch
        :model-value="chosen.includes(project.id)"
        :label="project.title"
        @update:model-value="choose(project.id, $event)"
      />
    </label>
  </section>
</template>
