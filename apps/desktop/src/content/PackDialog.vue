<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { iconFromUrl } from '../instance/icon'
import IconPicker from '../instance/IconPicker.vue'
import { loaderNames } from '../instance/loaders'
import { commands, type PackPlan, type PackSource } from '../ipc/bindings'
import { dialogs, downloadByHand } from '../shell/dialogs'
import { useContent } from '../stores/content'
import { useInstances } from '../stores/instances'
import ProgressBar from '../ui/ProgressBar.vue'
import StageBox from '../ui/StageBox.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import PackItems from './PackItems.vue'
import ProjectIcon from './ProjectIcon.vue'
import { filters } from './search'
import { sourceOf } from './sources'

/** Says what a modpack brings before anything is installed, in a new instance or in its own. */
const { t } = useI18n()
const { bytes } = useFormat()
const router = useRouter()
const instances = useInstances()
const content = useContent()

const what = computed(() => dialogs.pack)
const instance = computed(() => instances.byId(what.value.instance ?? ''))
const plan = ref<PackPlan>()
const failure = ref('')
const task = ref('')
const name = ref('')
const icon = ref<string | null>(null)
/** Optional files that the user does not want. */
const off = ref<string[]>([])

const progress = computed(() => instances.taskProgress(task.value))
const stage = computed(() => (failure.value ? 'failure' : plan.value ? 'plan' : 'loading'))
const optional = computed(() => plan.value?.items.filter((item) => item.optional) ?? [])
const manual = computed(() => plan.value?.items.filter((item) => item.manual).length ?? 0)
const inside = computed(() => plan.value?.items.filter((item) => item.inside && item.kind === 'mod') ?? [])
const loader = computed(() => plan.value?.loader)
const facts = computed(() => {
  const it = plan.value
  if (!it) return []
  const mods = it.items.filter((item) => item.kind === 'mod' && item.action !== 'remove').length
  return [
    it.link.number,
    it.game,
    loader.value ? `${loaderNames[loader.value.kind]} ${loader.value.version}` : loaderNames.vanilla,
    ...(mods ? [t(instance.value ? 'pack.mods_changed' : 'pack.mods', { count: mods })] : []),
    bytes(it.download),
  ].filter(Boolean)
})
const title = computed(() => {
  const project = plan.value?.link.title || what.value.project?.title || t('pack.one')
  return t(instance.value ? 'pack.update_title' : 'content.install_title', { name: project })
})

/** The newest one that fits what the user is looking for, better if it is finished. */
async function newest(project: string): Promise<string> {
  const all = await commands.projectVersions(project)
  const fits = all.filter(
    (one) =>
      (!filters.games.length || one.games.some((game) => filters.games.includes(game))) &&
      (!filters.loaders.length || one.loaders.some((loader) => filters.loaders.includes(loader))),
  )
  const some = !instance.value && fits.length ? fits : all
  return (some.find((one) => one.channel === 'release') ?? some[0])?.id ?? ''
}

let request = 0
async function read(): Promise<void> {
  const mine = ++request
  const { file, version, project } = what.value
  plan.value = undefined
  failure.value = ''
  off.value = []
  icon.value = null
  task.value = crypto.randomUUID()
  try {
    let source: PackSource
    if (file) {
      source = { type: 'file', value: file }
    } else {
      const id = version ?? (await newest(project?.id ?? ''))
      if (mine !== request) return
      if (sourceOf(id) === 'curseforge') {
        // The pack itself may have to be downloaded from its page.
        const { files } = await commands.projectVersion(id)
        if (mine !== request) return
        if (files.some((one) => !one.url) && !(await downloadByHand([id]))) {
          dialogs.pack.open = false
          return
        }
      }
      source = { type: 'version', value: id }
    }
    if (mine !== request) return
    const answer = await commands.planPack(source, instance.value?.id ?? null, task.value)
    if (mine !== request) return
    plan.value = answer
    name.value = answer.link.title.slice(0, 64)
    const picture = await iconFromUrl(answer.link.icon_url)
    if (mine === request) icon.value ??= picture
  } catch (error) {
    if (mine === request) failure.value = errorText(error)
  }
}
// Another one can arrive while this one is open, for example from a file.
watch(
  [what, () => what.value.open],
  ([, open]) => {
    if (open) return void read()
    request++
    // What was accepted is no longer the one that waits.
    commands.closePack().catch(console.warn)
  },
)
function choose(path: string, on: boolean): void {
  off.value = on ? off.value.filter((one) => one !== path) : [...off.value, path]
}

async function accept(): Promise<void> {
  const it = plan.value
  if (!it) return
  const byHand = it.items.flatMap((item) => item.manual ?? [])
  if (!(await downloadByHand(byHand)) || plan.value !== it) return
  const own = instance.value
  if (!own) {
    const made = commands.createPack(it.id, name.value.trim() || it.link.title, icon.value, off.value)
    dialogs.pack.open = false
    // It appears there with its progress.
    void router.push({ name: 'library' })
    await made.catch(report)
    return
  }
  const changing = commands.updatePack(own.id, it.id, off.value)
  dialogs.pack.open = false
  if (!(await content.change(own.id, changing))) return
  content.done(own.id, t('pack.updated', { name: it.link.title, version: it.link.number }))
  void instances.install(own.id)
}
</script>

<template>
  <UiModal v-model:open="dialogs.pack.open" :title>
    <StageBox :stage>
      <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ failure }} <UiButton @click="read">{{ t('state.retry') }}</UiButton>
      </p>
      <div v-else-if="!plan" class="grid gap-3 py-2" aria-busy="true">
        <p>{{ t('pack.reading') }}</p>
        <ProgressBar :value="progress" :label="t('pack.reading')" />
      </div>
      <div v-else class="grid gap-4">
        <div v-if="!instance" class="flex items-center gap-4">
          <IconPicker v-model="icon" :name />
          <label class="grid flex-1 gap-1.5">
            <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
            <span class="field"><input v-model="name" maxlength="64" :placeholder="plan.link.title"></span>
          </label>
        </div>
        <ul class="flex flex-wrap gap-1.5">
          <li v-for="fact in facts" :key="fact" class="fact">{{ fact }}</li>
        </ul>
        <p v-if="plan.summary && !instance">{{ plan.summary }}</p>
        <section v-if="optional.length">
          <h3 class="mb-1 text-sm">{{ t('pack.optional') }}</h3>
          <label v-for="one in optional" :key="one.path" class="flex items-center gap-3 py-1.5">
            <ProjectIcon :url="one.icon_url" :size="30" />
            <span class="min-w-0 flex-1 truncate font-semibold text-strong">{{ one.title }}</span>
            <ToggleSwitch
              :model-value="!off.includes(one.path)"
              :label="one.title"
              @update:model-value="choose(one.path, $event)"
            />
          </label>
        </section>
        <PackItems v-if="plan.items.length" :items="plan.items" />
        <p v-if="plan.others" class="text-soft">{{ t('pack.others', { count: plan.others }) }}</p>
        <p v-if="!plan.items.length && !plan.others">{{ t('pack.nothing') }}</p>
        <p v-if="manual" class="text-soft">{{ t('manual.some', { count: manual }) }}</p>
        <div v-if="inside.length" class="warn">
          <TriangleAlert :size="16" class="mt-0.5 flex-none" />
          <p>{{ t('pack.inside', { count: inside.length }) }}</p>
        </div>
        <section v-if="plan.kept.length">
          <h3 class="mb-1 text-sm">{{ t('pack.kept') }}</h3>
          <ul class="max-h-28 overflow-y-auto text-xs wrap-anywhere text-soft">
            <li v-for="path in plan.kept" :key="path">{{ path }}</li>
          </ul>
        </section>
        <p v-if="instance && instance.game !== plan.game" class="warn">
          <TriangleAlert :size="16" class="mt-0.5 flex-none" /> {{ t('game.worlds') }}
        </p>
      </div>
    </StageBox>
    <template #actions>
      <UiButton @click="dialogs.pack.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton variant="primary" :disabled="!plan || Boolean(instance?.activity)" @click="accept">
        {{ t(instance ? 'content.update' : 'create.confirm') }}
      </UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.fact {
  border-radius: var(--r-pill);
  padding: 2px 10px;
  background: var(--plain);
  font-size: 12px;
  font-weight: 600;
}
.warn {
  display: flex;
  gap: 8px;
  color: var(--warn-text);
}
</style>
