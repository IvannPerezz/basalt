<script setup lang="ts">
import { ArrowRight, Check, CircleHelp, CircleOff } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import PlanList from '../content/PlanList.vue'
import { errorText } from '../errors'
import { commands, type GameChange, type LoaderVersionId } from '../ipc/bindings'
import { dialogs, downloadByHand } from '../shell/dialogs'
import { useContent } from '../stores/content'
import { useInstances } from '../stores/instances'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import VersionFields from './VersionFields.vue'
import { loaderNames } from './loaders'
import { useVersions } from './versions'

/** Another version of the game or its loader. First it says what happens to each mod. */
const { t } = useI18n()
const instances = useInstances()
const content = useContent()
const versions = useVersions()
const { loader, game, loaderVersion, ready, load, failure: listFailure } = versions

const id = computed(() => dialogs.game.id)
const instance = computed(() => instances.byId(id.value))
const change = ref<GameChange>()
const loading = ref(false)
const working = ref(false)
const failure = ref('')

const target = computed<LoaderVersionId | null>(() =>
  loader.value === 'vanilla' ? null : { kind: loader.value, version: loaderVersion.value },
)
const same = computed(
  () =>
    instance.value?.game === game.value &&
    (instance.value.loader?.kind ?? 'vanilla') === loader.value &&
    (instance.value.loader?.version ?? '') === (target.value?.version ?? ''),
)
const empty = computed(() => {
  const it = change.value
  return it && !it.kept.length && !it.unknown.length && !it.incompatible.length && !it.plan.items.length
})

watch(
  () => dialogs.game.open,
  (open) => {
    if (!open || !instance.value) return
    failure.value = ''
    change.value = undefined
    void versions.start(instance.value)
  },
)

/** Each choice has its own answer, which arrives by itself. */
let request = 0
watch([game, loader, loaderVersion, ready], async () => {
  const mine = ++request
  change.value = undefined
  failure.value = ''
  loading.value = false
  if (!dialogs.game.open || !ready.value || same.value) return
  loading.value = true
  try {
    const answer = await commands.planGame(id.value, game.value, target.value)
    if (mine === request) change.value = answer
  } catch (error) {
    if (mine === request) failure.value = errorText(error)
  } finally {
    if (mine === request) loading.value = false
  }
})

async function apply(): Promise<void> {
  if (!change.value || !instance.value) return
  const { plan, incompatible } = change.value
  const text = t('game.changed', { name: instance.value.name, version: `${loaderNames[loader.value]} ${game.value}` })
  const byHand = plan.items.filter((item) => item.manual).map((item) => item.version)
  if (!(await downloadByHand(byHand))) return
  working.value = true
  const worked = await content.change(
    id.value,
    commands.changeGame(
      id.value,
      game.value,
      target.value,
      plan.items.map(({ kind, version, needed_by }) => ({ kind, version, needed: Boolean(needed_by) })),
      incompatible.map(({ path }) => path),
    ),
  )
  working.value = false
  if (!worked) return
  dialogs.game.open = false
  content.done(id.value, text)
  void instances.install(id.value)
}
</script>

<template>
  <UiModal v-model:open="dialogs.game.open" :title="t('game.change')">
    <div class="grid gap-4">
      <VersionFields :versions />
      <p v-if="listFailure || failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ listFailure || failure }}
        <UiButton v-if="listFailure" @click="load">{{ t('state.retry') }}</UiButton>
      </p>
      <CollapseBox :open="loading || Boolean(change)">
        <div v-if="loading" class="grid gap-2"><SkeletonBox v-for="i in 3" :key="i" class="h-9" /></div>
        <div v-else-if="change" class="grid gap-4">
          <p v-if="empty">{{ t('game.nothing') }}</p>
          <section v-if="change.plan.items.length || change.plan.problems.length">
            <h3 class="heading"><ArrowRight :size="16" /> {{ t('game.updated') }}</h3>
            <PlanList :plan="change.plan" />
          </section>
          <section v-if="change.incompatible.length">
            <h3 class="heading text-(--warn-text)"><CircleOff :size="16" /> {{ t('game.disabled') }}</h3>
            <p>{{ change.incompatible.map((one) => one.title).join(', ') }}</p>
          </section>
          <section v-if="change.unknown.length">
            <h3 class="heading"><CircleHelp :size="16" /> {{ t('game.unknown') }}</h3>
            <p>{{ change.unknown.join(', ') }}</p>
          </section>
          <section v-if="change.kept.length">
            <h3 class="heading text-(--good-text)"><Check :size="16" /> {{ t('game.kept') }}</h3>
            <p>{{ change.kept.join(', ') }}</p>
          </section>
          <p v-if="instance?.game !== game" class="text-soft">{{ t('game.worlds') }}</p>
        </div>
      </CollapseBox>
    </div>
    <template #actions>
      <UiButton @click="dialogs.game.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton variant="primary" :disabled="!change || same || !ready" :loading="working" @click="apply">
        {{ t('game.confirm') }}
      </UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.heading {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 4px;
  font-size: 14px;
}
</style>
