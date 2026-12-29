<script setup lang="ts">
import { ChevronDown, Download, FileX } from '@lucide/vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { useFormat } from '../format'
import { loaderNames } from '../instance/loaders'
import VersionPicker from '../instance/VersionPicker.vue'
import { commands, type ContentVersion, type InstanceView, type PluginServer, type ProjectKind } from '../ipc/bindings'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import { isSoftware, runs, softwareNames } from '../servers/software'
import { kindOf, works } from './kinds'
import RichText from './RichText.vue'

const { versions, kinds, instance, server, current } = defineProps<{
  versions: readonly ContentVersion[]
  kinds: readonly ProjectKind[]
  instance?: InstanceView | undefined
  server?: PluginServer | undefined
  /** Installed version. */
  current?: string | null | undefined
}>()
const emit = defineEmits<{ install: [version: ContentVersion] }>()
const { t } = useI18n()
const { compact, since } = useFormat()

const STEP = 25
const limit = ref(STEP)
const game = ref('')
const compatible = ref(true)
const games = computed(() => [...new Set(versions.flatMap((version) => version.games))].map((value) => ({ value })))
const shown = computed(() =>
  versions.filter(
    (version) =>
      (!game.value || version.games.includes(game.value)) &&
      (!compatible.value ||
        ((!instance || works(version, kindOf(version.loaders, kinds), instance)) &&
          (!server || runs(version, server)))),
  ),
)
const target = computed(() => (instance ?? server)?.name)
/** What can be installed somewhere. */
const usable = ({ loaders }: ContentVersion) =>
  kinds.includes('modpack') || kindOf(loaders, kinds) || (kinds.includes('plugin') && loaders.some(isSoftware))
const names: Record<string, string> = { ...loaderNames, ...softwareNames, iris: 'Iris', optifine: 'OptiFine' }
const about = ({ loaders, games: list }: ContentVersion) =>
  [
    loaders.flatMap((loader) => names[loader] ?? []).join(', '),
    // Some have more than fifty.
    list.length > 4 ? `${list[0]} – ${list.at(-1)}` : list.join(', '),
  ]
    .filter(Boolean)
    .join(' · ')

const opened = ref('')
const changes = ref<Record<string, string>>({})
async function open(id: string): Promise<void> {
  opened.value = opened.value === id ? '' : id
  if (changes.value[id] !== undefined) return
  try {
    const { changelog } = await commands.projectVersion(id)
    changes.value[id] = changelog ?? `<p>${t('project.no_changes')}</p>`
  } catch (error) {
    changes.value[id] = `<p>${errorText(error)}</p>`
  }
}
</script>

<template>
  <div class="grid gap-3">
    <div class="flex flex-wrap items-center gap-4">
      <label v-if="target" class="flex items-center gap-2.5">
        <ToggleSwitch v-model="compatible" :label="t('project.compatible', { name: target })" />
        {{ t('project.compatible', { name: target }) }}
      </label>
      <div v-if="!target || !compatible" class="w-72">
        <VersionPicker v-model="game" :choices="games" :label="t('create.game')" :empty="t('discover.any')">
          <UiButton class="mt-3 w-full" :disabled="!game" @click="game = ''">{{ t('discover.any') }}</UiButton>
        </VersionPicker>
      </div>
    </div>
    <StateMessage v-if="!shown.length" :icon="FileX" :title="t('project.no_versions')" :text="t('library.nothing_help')" />
    <ul class="grid gap-2">
      <li v-for="version in shown.slice(0, limit)" :key="version.id" class="version">
        <div class="flex items-center gap-3">
          <i class="channel" :class="version.channel" :title="t(`channel.${version.channel}`)" />
          <button type="button" class="min-w-0 flex-1 text-left" :aria-expanded="opened === version.id" @click="open(version.id)">
            <span class="flex items-center gap-1.5 font-semibold text-strong">
              <span class="truncate">{{ version.number }}</span>
              <ChevronDown :size="15" class="arrow" :class="{ open: opened === version.id }" />
            </span>
            <span class="block truncate text-xs text-soft">
              {{ about(version) }} · {{ since(version.published) }} · {{ compact(version.downloads) }}
              {{ t('discover.downloads').toLowerCase() }}
            </span>
          </button>
          <span v-if="version.id === current" class="font-semibold text-(--good-text)">{{ t('content.installed') }}</span>
          <UiButton v-else-if="usable(version)" @click="emit('install', version)">
            <Download /> {{ t('play.install') }}
          </UiButton>
        </div>
        <CollapseBox :open="opened === version.id">
          <RichText v-if="changes[version.id] !== undefined" class="px-5 pt-3 pb-1" :html="changes[version.id] ?? ''" />
          <SkeletonBox v-else class="mt-3 h-16" />
        </CollapseBox>
      </li>
    </ul>
    <UiButton v-if="shown.length > limit" class="justify-self-center" @click="limit += STEP">
      {{ t('project.more') }}
    </UiButton>
  </div>
</template>

<style scoped>
.version {
  border-radius: var(--r-card);
  padding: 10px 14px;
  background: var(--surface-3);
}
.channel {
  width: 9px;
  height: 9px;
  flex: none;
  border-radius: 50%;
  background: var(--good-text);
}
.channel.beta {
  background: var(--warn-text);
}
.channel.alpha {
  background: var(--danger-text);
}
.arrow {
  flex: none;
  transition: transform 0.2s;
}
.arrow.open {
  transform: rotate(180deg);
}
</style>
