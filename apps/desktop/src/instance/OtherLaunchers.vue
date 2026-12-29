<script setup lang="ts">
import { Check, FolderOpen, FolderSearch, TriangleAlert } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import ProjectIcon from '../content/ProjectIcon.vue'
import { errorCode, errorText, report } from '../errors'
import { commands, type OtherInstance, type OtherInstances, type OtherLauncher } from '../ipc/bindings'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import { iconFromUrl } from './icon'
import { loaderNames } from './loaders'

/** Instances of other launchers, to copy one. */
const ready = defineModel<boolean>('ready', { required: true })
const { t } = useI18n()

/** Names of products. */
const names: Record<OtherLauncher, string> = {
  prism: 'Prism Launcher / MultiMC',
  modrinth_app: 'Modrinth App',
  curse_forge: 'CurseForge',
  at_launcher: 'ATLauncher',
  official: 'Minecraft Launcher',
}
const found = ref<OtherInstances[]>()
const chosen = ref<{ folder: string; item: OtherInstance }>()
const withCommands = ref(false)
const failure = ref('')

onMounted(async () => {
  try {
    found.value = await commands.otherLaunchers()
  } catch (error) {
    found.value = []
    failure.value = errorText(error)
  }
})
watch(chosen, () => {
  ready.value = Boolean(chosen.value)
  withCommands.value = false
})

async function look(): Promise<void> {
  failure.value = ''
  try {
    const [folder] = await commands.choose('folder')
    if (!folder) return
    const one = await commands.otherInstances(folder)
    if (!one.items.length) failure.value = t('other.unknown')
    else found.value = [one, ...(found.value ?? []).filter((other) => other.folder !== one.folder)]
  } catch (error) {
    failure.value = errorCode(error) === 'not_found' ? t('other.unknown') : errorText(error)
  }
}

const describe = ({ game, loader }: OtherInstance) => `${loaderNames[loader?.kind ?? 'vanilla']} ${game}`
const isChosen = (folder: string, item: OtherInstance) =>
  chosen.value?.folder === folder && chosen.value.item.id === item.id
/** What could run anything on the computer. */
const risky = computed(() => {
  const { hooks, jvm_args } = chosen.value?.item.options ?? {}
  return [hooks?.before, hooks?.wrapper, hooks?.after, jvm_args].filter((one): one is string => Boolean(one))
})

/** Starts to copy it. The instance appears in the library with its progress. */
async function bring(): Promise<void> {
  if (!chosen.value) return
  const { folder, item } = chosen.value
  const accepted = withCommands.value
  const icon = await iconFromUrl(item.icon)
  commands.importInstance(folder, item.id, icon, accepted).catch(report)
}
defineExpose({ bring })
</script>

<template>
  <div class="grid gap-4">
    <div v-if="!found" class="grid gap-2" aria-busy="true"><SkeletonBox v-for="i in 3" :key="i" class="h-13" /></div>
    <StateMessage v-else-if="!found.length" :icon="FolderSearch" :title="t('other.none')" :text="t('other.none_help')" />
    <div v-else class="grid max-h-80 gap-4 overflow-y-auto" role="radiogroup" :aria-label="t('create.from.other')">
      <section v-for="one in found" :key="one.folder">
        <h3 class="mb-1.5 text-sm" :title="one.folder">{{ names[one.launcher] }}</h3>
        <ul class="grid gap-1.5">
          <li v-for="item in one.items" :key="item.id">
            <button
              type="button"
              role="radio"
              class="other"
              :class="{ on: isChosen(one.folder, item) }"
              :aria-checked="isChosen(one.folder, item)"
              @click="chosen = { folder: one.folder, item }"
            >
              <ProjectIcon :url="item.icon" :size="36" />
              <span class="min-w-0 flex-1">
                <span class="block truncate font-semibold text-strong">{{ item.name }}</span>
                <span class="block truncate text-xs text-soft">{{ describe(item) }}</span>
              </span>
              <Check v-if="isChosen(one.folder, item)" :size="17" class="text-strong" />
            </button>
          </li>
        </ul>
      </section>
    </div>
    <CollapseBox :open="risky.length > 0">
      <div class="grid gap-2">
        <p class="flex gap-2 text-(--warn-text)">
          <TriangleAlert :size="16" class="mt-0.5 flex-none" /> {{ t('other.commands') }}
        </p>
        <code v-for="one in risky" :key="one" class="command">{{ one }}</code>
        <label class="flex items-center justify-between gap-3 font-semibold text-strong">
          {{ t('other.with_commands') }}
          <ToggleSwitch v-model="withCommands" :label="t('other.with_commands')" />
        </label>
      </div>
    </CollapseBox>
    <p v-if="failure" role="alert" class="text-(--danger-text)">{{ failure }}</p>
    <div class="flex items-center justify-between gap-3">
      <p class="text-soft">{{ t('other.copy') }}</p>
      <UiButton @click="look"><FolderOpen /> {{ t('other.look') }}</UiButton>
    </div>
  </div>
</template>

<style scoped>
.other {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 12px;
  border-radius: var(--r-area);
  padding: 8px 14px 8px 10px;
  background: var(--plain);
  box-shadow: inset 0 0 0 1.5px transparent;
  text-align: left;
  transition:
    background-color 0.2s,
    box-shadow 0.2s;
}
.other:hover {
  background: var(--plain-hover);
}
.other.on {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  box-shadow: inset 0 0 0 1.5px var(--accent);
}
.command {
  max-height: 90px;
  overflow: auto;
  border-radius: 8px;
  padding: 6px 10px;
  background: var(--plain);
  font-size: 12px;
  overflow-wrap: anywhere;
}
</style>
