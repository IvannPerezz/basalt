<script setup lang="ts">
import { ChevronDown, CircleCheck, TriangleAlert } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { commands, type InstallPlan, type InstanceView, type Update } from '../ipc/bindings'
import { useContent } from '../stores/content'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import PlanList from './PlanList.vue'
import ProjectIcon from './ProjectIcon.vue'
import RichText from './RichText.vue'

const { instance } = defineProps<{ instance: InstanceView }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const content = useContent()

const updates = ref<Update[]>()
const chosen = ref<ReadonlySet<string>>(new Set())
const failure = ref('')
const working = ref(false)
/** Shown only if updating means something more than what was chosen. */
const plans = ref<{ world: string | null; plan: InstallPlan }[]>()
const picked = computed(() => (updates.value ?? []).filter((one) => chosen.value.has(one.path)))

async function check(): Promise<void> {
  updates.value = undefined
  plans.value = undefined
  failure.value = ''
  try {
    const found = await commands.checkUpdates(instance.id)
    updates.value = found
    chosen.value = new Set(found.filter((one) => !one.held_by).map((one) => one.path))
  } catch (error) {
    failure.value = errorText(error)
  }
}
watch(open, (isOpen) => {
  if (isOpen) void check()
})
function choose(path: string, on: boolean): void {
  const next = new Set(chosen.value)
  if (on) next.add(path)
  else next.delete(path)
  chosen.value = next
}

const changes = ref<Record<string, string>>({})
const reading = ref('')
async function read(version: string): Promise<void> {
  reading.value = reading.value === version ? '' : version
  if (changes.value[version] !== undefined) return
  try {
    const { changelog } = await commands.projectVersion(version)
    changes.value[version] = changelog ?? `<p>${t('project.no_changes')}</p>`
  } catch (error) {
    changes.value[version] = `<p>${errorText(error)}</p>`
  }
}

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
      found.push({ world, plan: await commands.planContent(instance.id, requests, world) })
    }
    const expected = new Set(picked.value.map((one) => one.version))
    const surprising = found.some(
      ({ plan }) => plan.problems.length || plan.items.some((item) => !expected.has(item.version)),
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
  for (const { world, plan } of found) {
    if (!(await content.install(instance.id, plan, world, t('content.updated', { count: plan.items.length })))) break
  }
  working.value = false
}
</script>

<template>
  <UiModal v-model:open="open" wide :title="t('content.updates')">
    <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
      {{ failure }} <UiButton @click="check">{{ t('state.retry') }}</UiButton>
    </p>
    <div v-else-if="plans" class="grid gap-4">
      <p>{{ t('content.update_review') }}</p>
      <PlanList v-for="{ world, plan } in plans" :key="world ?? ''" :plan />
    </div>
    <div v-else-if="!updates" class="grid gap-3" aria-busy="true">
      <SkeletonBox v-for="i in 3" :key="i" class="h-11" />
    </div>
    <StateMessage
      v-else-if="!updates.length"
      :icon="CircleCheck"
      :title="t('content.up_to_date')"
      :text="t('content.up_to_date_help')"
    />
    <ul v-else class="grid gap-1">
      <li v-for="one in updates" :key="one.path" class="py-1">
        <div class="flex items-center gap-3">
          <ProjectIcon :url="one.project.icon_url" :size="38" />
          <button type="button" class="min-w-0 flex-1 text-left" :aria-expanded="reading === one.version" @click="read(one.version)">
            <span class="flex items-center gap-1.5 font-semibold text-strong">
              <span class="truncate">{{ one.project.title }}</span>
              <ChevronDown :size="15" class="flex-none transition-transform" :class="{ 'rotate-180': reading === one.version }" />
            </span>
            <span class="block truncate text-xs text-soft">
              {{ one.from }} → {{ one.number }}<template v-if="one.world"> · {{ one.world }}</template>
            </span>
          </button>
          <ToggleSwitch
            :model-value="chosen.has(one.path)"
            :label="one.project.title"
            @update:model-value="choose(one.path, $event)"
          />
        </div>
        <p v-if="one.held_by" class="mt-1 flex gap-2 text-(--warn-text)">
          <TriangleAlert :size="16" class="mt-0.5 flex-none" /> {{ t('content.held', { name: one.held_by }) }}
        </p>
        <CollapseBox :open="reading === one.version">
          <RichText v-if="changes[one.version] !== undefined" class="max-h-64 overflow-y-auto py-3" :html="changes[one.version] ?? ''" />
          <SkeletonBox v-else class="my-2 h-12" />
        </CollapseBox>
      </li>
    </ul>
    <template #actions>
      <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton v-if="plans" variant="primary" :loading="working" @click="apply(plans)">
        {{ t('content.update') }}
      </UiButton>
      <UiButton v-else-if="updates?.length" variant="primary" :disabled="!picked.length" :loading="working" @click="review">
        {{ t('content.update_count', { count: picked.length }) }}
      </UiButton>
    </template>
  </UiModal>
</template>
