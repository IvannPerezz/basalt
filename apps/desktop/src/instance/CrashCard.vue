<script setup lang="ts">
import { FileText, TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Crash, InstanceView } from '../ipc/bindings'
import { openOptions } from '../shell/dialogs'
import UiButton from '../ui/UiButton.vue'
import { explainCrash } from './crash'
import { openReport } from './logs'

/** Why the game closed by itself. */
const { crash } = defineProps<{ instance: InstanceView; crash: Crash }>()
const { t } = useI18n()
const reason = computed(() => explainCrash(crash.cause, (key, values) => t(key, values ?? {})))
/** Problems that are solved in the options. */
const fixable = computed(() =>
  ['bad_argument', 'wrong_java', 'out_of_memory', 'not_enough_memory'].includes(crash.cause.type),
)
</script>

<template>
  <section role="alert" class="crash">
    <TriangleAlert class="mt-0.5 flex-none text-(--danger-text)" />
    <div class="min-w-0 flex-1">
      <h2 class="text-base">{{ t('crash.title') }}</h2>
      <p class="mt-0.5">{{ reason.text }}</p>
      <ul v-if="reason.items.length" class="mt-1 max-h-32 list-disc overflow-y-auto pl-5 select-text">
        <li v-for="item in reason.items" :key="item">{{ item }}</li>
      </ul>
      <p v-if="typeof crash.code === 'number'" class="mt-1 text-xs text-soft">
        {{ t('crash.code', { code: crash.code }) }}
      </p>
    </div>
    <div class="flex flex-wrap gap-2">
      <UiButton v-if="crash.report" @click="openReport(crash.report)">
        <FileText /> {{ t('crash.report') }}
      </UiButton>
      <UiButton v-if="fixable" @click="openOptions(instance.id, 'java')">{{ t('instance.options') }}</UiButton>
    </div>
  </section>
</template>

<style scoped>
.crash {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  gap: 12px;
  border-radius: var(--r-card);
  padding: 14px;
  background: color-mix(in srgb, var(--danger) 14%, var(--surface-2));
}
</style>
