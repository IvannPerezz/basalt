<script setup lang="ts">
import { CircleCheck } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import type { ContentRequest, InstallPlan, Update } from '../ipc/bindings'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StageBox from '../ui/StageBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import PlanList from './PlanList.vue'
import UpdateCard from './UpdateCard.vue'

/** The same for an instance and for a server. */
const { check, plan, install } = defineProps<{
  game: string
  check: () => Promise<Update[]>
  plan: (requests: ContentRequest[], world: string | null) => Promise<InstallPlan>
  install: (plan: InstallPlan, world: string | null, text: string) => Promise<boolean>
}>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()

const updates = ref<Update[]>()
const chosen = ref<ReadonlySet<string>>(new Set())
const failure = ref('')
const working = ref(false)
/** Shown only if updating means something more than what was chosen. */
const plans = ref<{ world: string | null; plan: InstallPlan }[]>()
const picked = computed(() => (updates.value ?? []).filter((one) => chosen.value.has(one.path)))

async function look(): Promise<void> {
  updates.value = undefined
  plans.value = undefined
  failure.value = ''
  try {
    const found = await check()
    updates.value = found
    chosen.value = new Set(found.filter((one) => !one.held_by).map((one) => one.path))
  } catch (error) {
    failure.value = errorText(error)
  }
}
watch(open, (isOpen) => {
  if (isOpen) void look()
})
function choose(path: string, on: boolean): void {
  const next = new Set(chosen.value)
  if (on) next.add(path)
  else next.delete(path)
  chosen.value = next
}
const chooseAll = () => (chosen.value = new Set(updates.value?.map((one) => one.path)))
const stage = computed(() => {
  if (failure.value) return 'failure'
  if (plans.value) return 'review'
  return updates.value ? 'list' : 'loading'
})

/** Data packs belong to a world, so each one has its own plan. */
async function review(): Promise<void> {
  working.value = true
  failure.value = ''
  try {
    const worlds = [...new Set(picked.value.map((one) => one.world ?? null))]
    const found = []
    for (const world of worlds) {
      const requests = picked.value
        .filter((one) => (one.world ?? null) === world)
        .map(({ project, kind, version }) => ({ project: project.id, kind, version }))
      found.push({ world, plan: await plan(requests, world) })
    }
    const expected = new Set(picked.value.map((one) => one.version))
    const surprising = found.some(
      (one) => one.plan.problems.length || one.plan.items.some((item) => !expected.has(item.version)),
    )
    if (surprising) plans.value = found
    else await apply(found)
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    working.value = false
  }
}

async function apply(found: { world: string | null; plan: InstallPlan }[]): Promise<void> {
  working.value = true
  open.value = false
  for (const one of found) {
    if (!(await install(one.plan, one.world, t('content.updated', { count: one.plan.items.length })))) break
  }
  working.value = false
}
</script>

<template>
  <UiModal v-model:open="open" wide :title="t('content.updates')">
    <StageBox :stage>
      <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ failure }} <UiButton @click="look">{{ t('state.retry') }}</UiButton>
      </p>
      <div v-else-if="plans" class="grid gap-4">
        <p>{{ t('content.update_review') }}</p>
        <PlanList v-for="one in plans" :key="one.world ?? ''" :plan="one.plan" />
      </div>
      <div v-else-if="!updates" class="grid gap-2" aria-busy="true">
        <SkeletonBox v-for="i in 3" :key="i" class="h-16" />
      </div>
      <StateMessage
        v-else-if="!updates.length"
        :icon="CircleCheck"
        :title="t('content.up_to_date')"
        :text="t('content.up_to_date_help')"
      />
      <ul v-else class="grid gap-2">
        <UpdateCard
          v-for="(one, i) in updates"
          :key="one.path"
          :update="one"
          :game
          :order="i"
          :model-value="chosen.has(one.path)"
          @update:model-value="choose(one.path, $event)"
        />
      </ul>
    </StageBox>
    <template v-if="!failure && updates?.length" #actions>
      <template v-if="plans">
        <UiButton @click="plans = undefined">{{ t('nav.back') }}</UiButton>
        <UiButton variant="primary" :loading="working" @click="apply(plans)">{{ t('content.update') }}</UiButton>
      </template>
      <template v-else>
        <p class="mr-auto self-center text-soft tabular-nums" aria-live="polite">
          {{ t('content.chosen', { count: picked.length, total: updates.length }) }}
        </p>
        <UiButton v-if="picked.length < updates.length" @click="chooseAll">{{ t('content.choose_all') }}</UiButton>
        <UiButton variant="primary" :disabled="!picked.length" :loading="working" @click="review">
          {{ picked.length ? t('content.update_count', { count: picked.length }) : t('content.update') }}
        </UiButton>
      </template>
    </template>
  </UiModal>
</template>
