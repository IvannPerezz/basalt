<script setup lang="ts">
import { Box, FolderOpen, TriangleAlert } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import LoaderPill from '../content/LoaderPill.vue'
import { platformsOf, type Platform } from '../content/platforms'
import type { OtherInstance } from '../ipc/bindings'
import { vPress } from '../motion'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StageBox from '../ui/StageBox.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import CheckMark from './CheckMark.vue'
import InstanceIcon from './InstanceIcon.vue'
import LauncherLogo from './LauncherLogo.vue'
import { launcherNames, riskOf, type Others } from './others'

/** Launchers to choose, and then their instances. */
const { others, anywhere = false } = defineProps<{
  others: Others
  /** Any other folder can be looked at too. */
  anywhere?: boolean
}>()
const { found, step, from, withCommands, failure, sources, lists, risky, toggle, look, isChosen, choose } = others
const { t } = useI18n()

const platformOf = ({ loader }: OtherInstance): Platform =>
  (loader ? platformsOf([loader.kind])[0] : undefined) ?? { name: 'Vanilla', icon: Box }
const hasAll = (folder: string, items: readonly OtherInstance[]) => items.every((item) => isChosen(folder, item))
</script>

<template>
  <StageBox :stage="step">
    <div v-if="step === 'from'" class="grid gap-3">
      <div v-if="!found" class="grid gap-2" aria-busy="true"><SkeletonBox v-for="i in 3" :key="i" class="h-16" /></div>
      <ul v-else class="grid gap-2">
        <li v-for="source in sources" :key="source.found?.folder ?? source.launcher">
          <button
            v-if="source.found"
            v-press
            type="button"
            role="checkbox"
            class="other"
            :class="{ on: from.includes(source.found.folder) }"
            :aria-checked="from.includes(source.found.folder)"
            :title="source.found.folder"
            @click="toggle(source.found.folder)"
          >
            <LauncherLogo :launcher="source.launcher" :size="34" class="flex-none" />
            <span class="min-w-0 flex-1">
              <span class="block truncate font-semibold text-strong">{{ launcherNames[source.launcher] }}</span>
              <span class="block text-xs text-soft">{{ t('other.count', source.found.items.length) }}</span>
            </span>
            <CheckMark :on="from.includes(source.found.folder)" />
          </button>
          <div v-else class="other missing">
            <LauncherLogo :launcher="source.launcher" :size="34" class="flex-none" />
            <span class="min-w-0 flex-1">
              <span class="block truncate font-semibold text-strong">{{ launcherNames[source.launcher] }}</span>
              <span class="block text-xs text-soft">{{ t('other.missing') }}</span>
            </span>
            <UiButton :aria-label="`${t('other.look')}: ${launcherNames[source.launcher]}`" @click="look"><FolderOpen /> {{ t('other.look') }}</UiButton>
          </div>
        </li>
      </ul>
      <UiButton v-if="anywhere && found" class="justify-self-end" @click="look"><FolderOpen /> {{ t('other.elsewhere') }}</UiButton>
    </div>

    <div v-else class="grid gap-4">
      <div class="list" :class="{ short: risky.length }">
        <section v-for="one in lists" :key="one.folder">
          <header class="mb-2 flex items-center gap-2.5">
            <LauncherLogo :launcher="one.launcher" :size="20" />
            <h3 class="min-w-0 flex-1 truncate text-sm" :title="one.folder">{{ launcherNames[one.launcher] }}</h3>
            <UiButton variant="quiet" @click="choose(one.folder, one.items, !hasAll(one.folder, one.items))">
              {{ t(hasAll(one.folder, one.items) ? 'other.none' : 'other.all') }}
            </UiButton>
          </header>
          <ul class="grid gap-2">
            <li v-for="item in one.items" :key="item.id">
              <button
                v-press
                type="button"
                role="checkbox"
                class="other"
                :class="{ on: isChosen(one.folder, item) }"
                :aria-checked="isChosen(one.folder, item)"
                @click="choose(one.folder, [item], !isChosen(one.folder, item))"
              >
                <InstanceIcon :instance="item" :size="44" />
                <span class="min-w-0 flex-1">
                  <span class="block truncate font-semibold text-strong">{{ item.name }}</span>
                  <span class="mt-1 flex flex-wrap gap-1.5">
                    <span class="pill">{{ item.game }}</span>
                    <LoaderPill :platform="platformOf(item)" />
                    <span class="pill">{{ t('other.mods', item.mods) }}</span>
                  </span>
                </span>
                <CheckMark :on="isChosen(one.folder, item)" />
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
          <div class="grid max-h-32 gap-2 overflow-y-auto">
            <div v-for="{ folder, item } in risky" :key="`${folder}/${item.id}`" class="grid gap-1">
              <span class="text-xs font-semibold text-strong">{{ item.name }}</span>
              <code v-for="line in riskOf(item)" :key="line" class="command">{{ line }}</code>
            </div>
          </div>
          <label class="flex items-center justify-between gap-3 font-semibold text-strong">
            {{ t('other.with_commands') }}
            <ToggleSwitch v-model="withCommands" :label="t('other.with_commands')" />
          </label>
        </div>
      </CollapseBox>
    </div>
  </StageBox>
  <p v-if="failure" role="alert" class="mt-3 text-(--danger-text)">{{ failure }}</p>
</template>

<style scoped>
.list {
  display: grid;
  max-height: min(430px, calc(100vh - 330px));
  gap: 18px;
  overflow-y: auto;
}
/* The commands of the instances need their own room. */
.list.short {
  max-height: max(150px, min(430px, calc(100vh - 510px)));
}
.other {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 14px;
  border-radius: var(--r-card);
  padding: 11px 14px;
  background: var(--plain);
  box-shadow: inset 0 0 0 1.5px transparent;
  text-align: left;
  transition:
    background-color 0.2s,
    box-shadow 0.2s;
}
button.other:hover {
  background: var(--plain-hover);
}
.other.on,
button.other.on:hover {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  box-shadow: inset 0 0 0 1.5px var(--accent);
}
.missing :is(img, svg):first-child {
  opacity: 0.55;
}
.pill {
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  font-size: 12px;
  font-weight: 600;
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
