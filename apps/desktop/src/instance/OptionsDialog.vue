<script setup lang="ts">
import {
  AppWindow,
  ArrowLeftRight,
  ChevronRight,
  Coffee,
  Copy,
  FolderPlus,
  Hammer,
  Info,
  RotateCcw,
  Settings,
  Terminal,
  Trash2,
  Wrench,
} from '@lucide/vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'

import PackCard from '../content/PackCard.vue'
import { errorText } from '../errors'
import { commands, type GameOptions, type InstanceEdit } from '../ipc/bindings'
import JavaPath from '../settings/JavaPath.vue'
import SettingRow from '../settings/SettingRow.vue'
import { dialogs, openGame, openNewGroup, openRemove, type OptionsSection } from '../shell/dialogs'
import { useApp } from '../stores/app'
import { useInstances } from '../stores/instances'
import SideTabs from '../ui/SideTabs.vue'
import TabPanel from '../ui/TabPanel.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiSelect from '../ui/UiSelect.vue'
import { duplicate } from './duplicate'
import GameOptionsForm from './GameOptionsForm.vue'
import IconPicker from './IconPicker.vue'
import InstanceIcon from './InstanceIcon.vue'
import { loaderNames } from './loaders'

/** Settings of an instance. Each change is saved by itself. */
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const app = useApp()
const instances = useInstances()

const instance = computed(() => instances.byId(dialogs.options.id))
const busy = computed(() => Boolean(instance.value?.activity))
const close = () => (dialogs.options.open = false)

const icons = { general: Info, installation: Wrench, window: AppWindow, java: Coffee, hooks: Terminal }
const names = Object.keys(icons) as OptionsSection[]
const tab = ref<OptionsSection>('general')
const tabs = computed(() => names.map((value) => ({ value, label: t(`options.tab.${value}`), icon: icons[value] })))

type Draft = Pick<InstanceEdit, 'name' | 'icon' | 'options'>
const draft = ref<Draft>({ name: '', options: {} })
/** Its instance, which can stop being the one of the dialog before the last change is saved. */
let editing = ''
let changed = false
let timer: ReturnType<typeof setTimeout> | undefined
const failure = ref('')

function change(part: Partial<Draft>): void {
  draft.value = { ...draft.value, ...part }
  changed = true
  clearTimeout(timer)
  // Not once for each letter.
  timer = setTimeout(() => void save(), 400)
}
async function save(): Promise<void> {
  clearTimeout(timer)
  const now = instances.byId(editing)
  // While there is no name, the one it had stays.
  if (!changed || !now) return
  changed = false
  const { name, icon = null, options } = draft.value
  try {
    await commands.editInstance(editing, { name: name.trim() || now.name, icon, group: now.group ?? null, options })
    failure.value = ''
  } catch (error) {
    failure.value = errorText(error)
  }
}
onBeforeUnmount(() => void save())

watch(
  () => dialogs.options.open,
  (open) => {
    if (!open) {
      // What was being written counts too.
      if (document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement)
        document.activeElement.blur()
      void save()
      return
    }
    if (!instance.value) return
    const { id, name, icon = null, options } = instance.value
    editing = id
    changed = false
    draft.value = { name, icon, options: { ...options } }
    tab.value = dialogs.options.section
    failure.value = ''
  },
)
// It was deleted, or something here opened another page.
watch(instance, (still) => !still && close())
watch(() => route.fullPath, close)

const group = computed({
  get: () => instance.value?.group ?? '',
  set: (name) => void save().then(() => instances.setGroup(editing, name || null)),
})
const groups = computed(() => [
  { value: '', label: t('library.no_group') },
  ...instances.groups.map((value) => ({ value, label: value })),
])
const shares = computed(() => app.settings?.share.options || app.settings?.share.resource_packs)
const loader = computed(() => instance.value?.loader)

const copying = ref(false)
async function copy(): Promise<void> {
  if (!instance.value) return
  await save()
  copying.value = true
  const worked = await duplicate(instance.value)
  copying.value = false
  if (worked) close()
}
function repair(): void {
  void instances.install(dialogs.options.id, true)
  close()
}

/** What each section can change. */
const parts = {
  java: ['java', 'memory_mb', 'jvm_args', 'env'],
  window: ['fullscreen', 'resolution'],
  hooks: ['hooks'],
} as const satisfies Record<string, readonly (keyof GameOptions)[]>
const part = computed(() => (tab.value in parts ? (tab.value as keyof typeof parts) : undefined))
const own = computed(() => part.value && parts[part.value].some((key) => (draft.value.options[key] ?? null) !== null))
function reset(): void {
  if (!part.value) return
  const none = Object.fromEntries(parts[part.value].map((key) => [key, null]))
  change({ options: { ...draft.value.options, ...none } })
}
const general = () => router.push({ name: 'settings', params: { section: 'defaults' } })
</script>

<template>
  <UiModal v-model:open="dialogs.options.open" large :title="`${instance?.name ?? ''}: ${t('instance.options')}`">
    <template #title>
      <span class="flex min-w-0 items-center gap-2.5">
        <InstanceIcon v-if="instance" :instance :size="30" />
        <span class="truncate text-soft">{{ instance?.name }}</span>
        <ChevronRight :size="18" class="flex-none text-soft" />
        <span class="flex-none">{{ t('instance.options') }}</span>
      </span>
    </template>
    <div class="grid min-h-0 flex-1 grid-cols-[170px_minmax(0,1fr)] gap-6">
      <SideTabs v-model="tab" :options="tabs" :label="t('instance.options')" />
      <div class="page">
        <p v-if="failure" role="alert" class="mb-4 text-(--danger-text)">{{ failure }}</p>
        <TabPanel v-if="instance" :index="names.indexOf(tab)" vertical :aria-label="t(`options.tab.${tab}`)" class="grid gap-6">
          <template v-if="tab === 'general'">
            <div class="flex items-start gap-8">
              <div class="grid min-w-0 flex-1 gap-5">
                <label class="grid gap-2">
                  <span class="title">{{ t('instance.name') }}</span>
                  <span class="field">
                    <input
                      :value="draft.name"
                      maxlength="64"
                      autocomplete="off"
                      spellcheck="false"
                      @input="change({ name: ($event.target as HTMLInputElement).value })"
                    >
                  </span>
                </label>
                <section class="grid gap-2">
                  <h3 class="title">{{ t('instance.group') }}</h3>
                  <div class="flex flex-wrap gap-2">
                    <UiSelect v-if="instances.groups.length" v-model="group" :options="groups" :label="t('instance.group')" />
                    <UiButton @click="openNewGroup(instance.id)"><FolderPlus /> {{ t('group.new') }}</UiButton>
                  </div>
                </section>
              </div>
              <IconPicker :model-value="draft.icon ?? null" :name="draft.name" @update:model-value="change({ icon: $event })" />
            </div>
            <SettingRow v-if="shares" :label="t('options.share')" :help="t('options.share_help')">
              <ToggleSwitch
                :model-value="!draft.options.apart"
                :label="t('options.share')"
                @update:model-value="change({ options: { ...draft.options, apart: $event ? null : true } })"
              />
            </SettingRow>
            <SettingRow :label="t('options.duplicate')" :help="t('options.duplicate_help')">
              <UiButton :disabled="busy" :loading="copying" @click="copy">
                <Copy v-if="!copying" /> {{ t('instance.duplicate') }}
              </UiButton>
            </SettingRow>
            <SettingRow :label="t('options.remove')" :help="t('instance.remove_help')">
              <UiButton variant="danger" :disabled="busy" @click="openRemove(instance.id)">
                <Trash2 /> {{ t('instance.remove') }}
              </UiButton>
            </SettingRow>
          </template>

          <template v-else-if="tab === 'installation'">
            <section class="grid gap-2">
              <h3 class="title">{{ t('options.installed') }}</h3>
              <dl class="facts">
                <div><dt>{{ t('create.loader') }}</dt><dd>{{ loaderNames[loader?.kind ?? 'vanilla'] }}</dd></div>
                <div><dt>{{ t('options.game') }}</dt><dd>{{ instance.game }}</dd></div>
                <div v-if="loader"><dt>{{ t('options.loader_version', { name: loaderNames[loader.kind] }) }}</dt><dd>{{ loader.version }}</dd></div>
              </dl>
            </section>
            <section v-if="instance.pack" class="grid gap-2">
              <h3 class="title">{{ t('options.pack') }}</h3>
              <PackCard :instance :pack="instance.pack" class="bg-(--plain)!" />
              <p>{{ t('options.pack_help') }}</p>
            </section>
            <SettingRow v-else :label="t('options.versions')" :help="t('options.change_help')">
              <UiButton :disabled="busy" @click="openGame(instance.id)"><ArrowLeftRight /> {{ t('game.change') }}</UiButton>
            </SettingRow>
            <SettingRow :label="t('options.repair')" :help="t('options.repair_help')">
              <UiButton :disabled="busy" @click="repair"><Hammer /> {{ t('instance.repair') }}</UiButton>
            </SettingRow>
          </template>

          <template v-else-if="part">
            <header class="source">
              <div class="min-w-48 flex-1">
                <h3 class="title">{{ t(`options.tab.${tab}`) }}</h3>
                <p class="text-soft">{{ t(own ? 'options.own' : 'options.shared') }}</p>
              </div>
              <UiButton v-if="own" @click="reset"><RotateCcw /> {{ t('options.reset') }}</UiButton>
              <UiButton v-else @click="general"><Settings /> {{ t('options.general') }}</UiButton>
            </header>
            <div v-if="part === 'java'" class="grid gap-2">
              <h3 class="title">{{ t('java.executable') }}</h3>
              <JavaPath
                :model-value="draft.options.java ?? null"
                :label="t('java.executable')"
                @update:model-value="change({ options: { ...draft.options, java: $event } })"
              />
            </div>
            <GameOptionsForm
              :model-value="draft.options"
              :general="app.settings?.game ?? {}"
              :part
              @update:model-value="change({ options: $event })"
            />
          </template>
        </TabPanel>
      </div>
    </div>
  </UiModal>
</template>

<style scoped>
/* What moves is clipped at the sides, but not the outline of what has the focus. */
.page {
  min-height: 0;
  overflow: hidden auto;
  margin: 0 -12px -4px -4px;
  padding: 2px 12px 16px 4px;
}
.title {
  color: var(--text-strong);
  font-size: 1rem;
  font-weight: 600;
}
.facts {
  display: grid;
  gap: 10px;
  border-radius: var(--r-card);
  padding: 14px 16px;
  background: var(--plain);
}
.facts > div {
  display: flex;
  justify-content: space-between;
  gap: 16px;
}
.facts dd {
  color: var(--text-strong);
  font-weight: 600;
}
.source {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
  border-bottom: 1px solid var(--plain-line);
  padding-bottom: 18px;
}
</style>
