<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { describe } from '../instance/loaders'
import { errorText } from '../errors'
import { commands, type InstallPlan } from '../ipc/bindings'
import { dialogs } from '../shell/dialogs'
import { useContent } from '../stores/content'
import { useInstances } from '../stores/instances'
import SkeletonBox from '../ui/SkeletonBox.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiSelect from '../ui/UiSelect.vue'
import UiTabs from '../ui/UiTabs.vue'
import type { Kind } from './kinds'
import PlanList from './PlanList.vue'
import ProjectIcon from './ProjectIcon.vue'

/** Says everything that will be installed, before doing it. */
const { t } = useI18n()
const instances = useInstances()
const content = useContent()

const id = ref('')
const kind = ref<Kind>('mod')
const world = ref('')
const worlds = ref<string[]>([])
/** Optional projects that the user also wants. */
const extras = ref<string[]>([])
const plan = ref<InstallPlan>()
/** The first plan has them all: once chosen, they are no longer optional. */
const optional = ref<InstallPlan['optional']>([])
const loading = ref(false)
const failure = ref('')

const what = computed(() => dialogs.install)
const instance = computed(() => instances.byId(id.value))
const choices = computed(() =>
  instances.recent
    .filter((one) => kind.value !== 'mod' || one.loader)
    .map((one) => ({ value: one.id, label: `${one.name} · ${describe(one)}` })),
)
const kinds = computed(() => what.value.kinds.map((value) => ({ value, label: t(`kind.${value}`) })))
const worldChoices = computed(() => worlds.value.map((value) => ({ value, label: value })))
/** What was asked for cannot be installed. */
const blocked = computed(() => !plan.value?.items.some((item) => item.project.id === what.value.project.id))

let request = 0
async function review(first: boolean): Promise<void> {
  const mine = ++request
  failure.value = ''
  if (first) {
    plan.value = undefined
    optional.value = []
    extras.value = []
  }
  if (!id.value) return
  loading.value = true
  try {
    if (kind.value === 'datapack' && first) {
      const found = await commands.worlds(id.value)
      if (mine !== request) return
      worlds.value = found
      if (!found.includes(world.value)) world.value = found[0] ?? ''
    }
    if (kind.value === 'datapack' && !world.value) return
    const { project, version } = what.value
    const requests = [
      { project: project.id, kind: kind.value, version: version ?? null },
      ...extras.value.map((extra) => ({
        project: extra,
        kind: optional.value.find((one) => one.project.id === extra)?.kind ?? kind.value,
        version: null,
      })),
    ]
    const answer = await commands.planContent(id.value, requests, kind.value === 'datapack' ? world.value : null)
    if (mine !== request) return
    plan.value = answer
    if (first) optional.value = answer.optional
  } catch (error) {
    if (mine === request) failure.value = errorText(error)
  } finally {
    if (mine === request) loading.value = false
  }
}

watch(
  () => what.value.open,
  (open) => {
    if (!open) return
    const wanted = instances.byId(what.value.instance ?? '')
    kind.value =
      what.value.kinds.find((one) => one !== 'mod' || !wanted || wanted.loader) ?? what.value.kinds[0] ?? 'mod'
    id.value = wanted?.id ?? choices.value[0]?.value ?? ''
    world.value = what.value.world ?? ''
    void review(true)
  },
)
watch([id, kind], () => {
  if (!what.value.open) return
  if (!choices.value.some(({ value }) => value === id.value)) id.value = choices.value[0]?.value ?? ''
  void review(true)
})
function chooseWorld(name: string): void {
  world.value = name
  void review(false)
}
function choose(project: string, on: boolean): void {
  extras.value = on ? [...extras.value, project] : extras.value.filter((one) => one !== project)
  void review(false)
}

function install(): void {
  if (!plan.value || !instance.value) return
  dialogs.install.open = false
  void content.install(
    id.value,
    plan.value,
    kind.value === 'datapack' ? world.value : null,
    t('content.installed_in', { project: what.value.project.title, name: instance.value.name }),
  )
}
</script>

<template>
  <UiModal v-model:open="dialogs.install.open" :title="t('content.install_title', { name: what.project.title })">
    <div class="grid gap-4">
      <UiTabs v-if="kinds.length > 1" v-model="kind" :options="kinds" :label="t('content.kind')" role="radiogroup" />
      <p v-if="!choices.length" class="text-soft">
        {{ t(kind === 'mod' ? 'content.no_modded' : 'library.empty') }}
      </p>
      <template v-else>
        <div class="flex items-center justify-between gap-4">
          <span class="font-semibold text-strong">{{ t('content.instance') }}</span>
          <UiSelect v-model="id" :options="choices" :label="t('content.instance')" />
        </div>
        <div v-if="kind === 'datapack' && worlds.length" class="flex items-center justify-between gap-4">
          <span class="font-semibold text-strong">{{ t('content.world') }}</span>
          <UiSelect
            :model-value="world"
            :options="worldChoices"
            :label="t('content.world')"
            @update:model-value="chooseWorld"
          />
        </div>
        <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
          {{ failure }} <UiButton @click="review(true)">{{ t('state.retry') }}</UiButton>
        </p>
        <div v-else-if="plan" :aria-busy="loading" class="grid gap-4 transition-opacity" :class="{ 'opacity-60': loading }">
          <PlanList :plan />
          <section v-if="optional.length">
            <h3 class="mb-1 text-sm">{{ t('plan.optional') }}</h3>
            <label v-for="one in optional" :key="one.project.id" class="flex items-center gap-3 py-1.5">
              <ProjectIcon :url="one.project.icon_url" :size="30" />
              <span class="min-w-0 flex-1 truncate font-semibold text-strong">{{ one.project.title }}</span>
              <ToggleSwitch
                :model-value="extras.includes(one.project.id)"
                :label="one.project.title"
                @update:model-value="choose(one.project.id, $event)"
              />
            </label>
          </section>
        </div>
        <div v-else-if="loading" class="grid gap-3">
          <SkeletonBox v-for="i in 2" :key="i" class="h-10" />
        </div>
        <p v-else-if="kind === 'datapack'" class="text-soft">{{ t('content.no_worlds') }}</p>
      </template>
    </div>
    <template #actions>
      <UiButton @click="dialogs.install.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton
        variant="primary"
        :disabled="blocked || loading || Boolean(instance?.activity)"
        :title="instance?.activity ? t('error.busy') : undefined"
        @click="install"
      >
        {{ t(plan?.problems.length && !blocked ? 'content.install_anyway' : 'play.install') }}
      </UiButton>
    </template>
  </UiModal>
</template>
