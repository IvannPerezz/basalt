<script setup lang="ts">
import { Plus } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import OptionalItems from '../content/OptionalItems.vue'
import PlanList from '../content/PlanList.vue'
import { errorText } from '../errors'
import { commands, type InstallPlan } from '../ipc/bindings'
import { dialogs, openPlugin, openServer } from '../shell/dialogs'
import { useServers } from '../stores/servers'
import SkeletonBox from '../ui/SkeletonBox.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiSelect from '../ui/UiSelect.vue'
import { describeServer } from './software'

/** Says everything that will be installed in a server, before doing it. */
const { t } = useI18n()
const servers = useServers()

const id = ref('')
const extras = ref<string[]>([])
const plan = ref<InstallPlan>()
/** The first plan has them all: once chosen, they are no longer optional. */
const optional = ref<InstallPlan['optional']>([])
const loading = ref(false)
const failure = ref('')

const what = computed(() => dialogs.plugin)
const server = computed(() => servers.byId(id.value))
const choices = computed(() =>
  servers.list.map((one) => ({ value: one.id, label: `${one.name} · ${describeServer(one)}` })),
)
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
    const { project, version } = what.value
    const requests = [project.id, ...extras.value].map((one, i) => ({
      project: one,
      kind: 'plugin' as const,
      version: i ? null : (version ?? null),
    }))
    const answer = await commands.planPlugins(id.value, requests)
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
  async (open) => {
    if (!open) return
    if (!servers.loaded) await servers.load()
    id.value = servers.byId(what.value.server ?? '')?.id ?? servers.list[0]?.id ?? ''
    void review(true)
  },
)
function move(to: string): void {
  id.value = to
  void review(true)
}
function choose(projects: string[]): void {
  extras.value = projects
  void review(false)
}
/** Comes back here with the new server. */
function register(): void {
  const { project, version } = what.value
  dialogs.plugin.open = false
  openServer('', (added) => openPlugin({ project, server: added, ...(version && { version }) }))
}

function install(): void {
  if (!plan.value || !server.value) return
  dialogs.plugin.open = false
  const { name } = server.value
  void servers.install(id.value, plan.value, t('plugins.installed_in', { project: what.value.project.title, name }))
}
</script>

<template>
  <UiModal v-model:open="dialogs.plugin.open" :title="t('content.install_title', { name: what.project.title })">
    <p v-if="servers.loaded && !choices.length" class="text-soft">{{ t('plugins.none_help') }}</p>
    <div v-else class="grid gap-4">
      <div class="flex items-center justify-between gap-4">
        <span class="font-semibold text-strong">{{ t('plugins.server') }}</span>
        <UiSelect :model-value="id" :options="choices" :label="t('plugins.server')" @update:model-value="move" />
      </div>
      <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ failure }} <UiButton @click="review(true)">{{ t('state.retry') }}</UiButton>
      </p>
      <div v-else-if="plan" :aria-busy="loading" class="grid gap-4 transition-opacity" :class="{ 'opacity-60': loading }">
        <PlanList :plan />
        <OptionalItems :model-value="extras" :items="optional" @update:model-value="choose" />
      </div>
      <div v-else class="grid gap-3"><SkeletonBox v-for="i in 2" :key="i" class="h-10" /></div>
    </div>
    <template #actions>
      <UiButton @click="dialogs.plugin.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton v-if="!choices.length" variant="primary" @click="register"><Plus /> {{ t('plugins.add') }}</UiButton>
      <UiButton v-else variant="primary" :disabled="blocked || loading || servers.busy.has(id)" @click="install">
        {{ t(plan?.problems.length && !blocked ? 'content.install_anyway' : 'play.install') }}
      </UiButton>
    </template>
  </UiModal>
</template>
