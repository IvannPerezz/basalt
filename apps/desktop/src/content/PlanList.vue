<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import type { InstallPlan, PlanProblem } from '../ipc/bindings'
import ProjectIcon from './ProjectIcon.vue'

/** What a change would install, and what does not fit. */
defineProps<{ plan: InstallPlan }>()
const { t } = useI18n()
const { bytes } = useFormat()

function explain(problem: PlanProblem): string {
  switch (problem.kind) {
    case 'no_version':
      return problem.needed_by
        ? t('plan.problem.missing', { project: problem.project, by: problem.needed_by })
        : t('plan.problem.no_version', { project: problem.project })
    case 'no_loader':
      return t('plan.problem.no_loader', { project: problem.project })
    case 'conflict':
      return t('plan.problem.conflict', { project: problem.project, with: problem.with })
    case 'locked':
      return t('plan.problem.locked', { project: problem.project, by: problem.needed_by })
    case 'external':
      return t('plan.problem.external', { file: problem.file, by: problem.needed_by })
  }
}
</script>

<template>
  <div class="grid gap-3">
    <ul v-if="plan.items.length" class="grid gap-1">
      <li v-for="item in plan.items" :key="item.version" class="flex items-center gap-3 py-1">
        <ProjectIcon :url="item.project.icon_url" :size="38" />
        <div class="min-w-0 flex-1">
          <p class="truncate font-semibold text-strong">{{ item.project.title }}</p>
          <p class="truncate text-xs text-soft">
            <template v-if="item.replaces && item.replaces !== item.number">{{ item.replaces }} → </template>
            {{ item.number }}
            <template v-if="item.needed_by"> · {{ t('plan.needed_by', { name: item.needed_by }) }}</template>
          </p>
        </div>
        <span v-if="item.manual" class="channel">{{ t('manual.by_hand') }}</span>
        <span v-if="item.channel !== 'release'" class="channel">{{ t(`channel.${item.channel}`) }}</span>
        <span class="text-xs text-soft tabular-nums">{{ bytes(item.size) }}</span>
      </li>
    </ul>
    <ul v-if="plan.problems.length" class="grid gap-1.5" role="alert">
      <li v-for="(problem, i) in plan.problems" :key="i" class="flex gap-2 text-(--warn-text)">
        <TriangleAlert :size="16" class="mt-0.5 flex-none" /> {{ explain(problem) }}
      </li>
    </ul>
  </div>
</template>

<style scoped>
.channel {
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain-hover);
  color: var(--warn-text);
  font-size: 11px;
  font-weight: 700;
}
</style>
