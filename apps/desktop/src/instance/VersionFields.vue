<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import CollapseBox from '../ui/CollapseBox.vue'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiTabs from '../ui/UiTabs.vue'
import VersionPicker from './VersionPicker.vue'
import type { useVersions } from './versions'

const { versions } = defineProps<{ versions: ReturnType<typeof useVersions> }>()
const { t } = useI18n()
const {
  loader,
  everything,
  game,
  loaderVersion,
  loadingGames,
  loadingVersions,
  loaderOptions,
  gameChoices,
  versionChoices,
  lastLoader,
} = versions
</script>

<template>
  <div class="grid gap-4">
    <div class="grid gap-1.5">
      <span class="font-semibold text-strong">{{ t('create.loader') }}</span>
      <UiTabs v-model="loader" :options="loaderOptions" :label="t('create.loader')" role="radiogroup" separate />
    </div>
    <div>
      <VersionPicker
        v-model="game"
        :choices="gameChoices"
        :label="t('create.game')"
        :loading="loadingGames"
        :empty="t('create.no_games')"
      >
        <label class="mt-3 flex items-center gap-2.5">
          <ToggleSwitch v-model="everything" :label="t('create.everything')" /> {{ t('create.everything') }}
        </label>
      </VersionPicker>
      <CollapseBox :open="loader !== 'vanilla'">
        <div class="pt-2">
          <VersionPicker
            v-model="loaderVersion"
            :choices="versionChoices"
            :label="t('create.loader_version', { loader: lastLoader })"
            :loading="loadingGames || loadingVersions"
            :empty="t('create.no_versions')"
          />
        </div>
      </CollapseBox>
    </div>
  </div>
</template>
