<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import GameOptionsForm from '../instance/GameOptionsForm.vue'
import type { GameOptions } from '../ipc/bindings'
import { useApp } from '../stores/app'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiTabs from '../ui/UiTabs.vue'
import SettingRow from './SettingRow.vue'

const { t } = useI18n()
const app = useApp()
const options = computed(() =>
  (['keep', 'minimize', 'close'] as const).map((value) => ({ value, label: t(`defaults.on_play.${value}`) })),
)
const channels = computed(() =>
  (['release', 'beta', 'alpha'] as const).map((value) => ({ value, label: t(`channel.${value}`) })),
)
/** The bar of the memory moves faster than it can be saved. */
let timer: ReturnType<typeof setTimeout> | undefined
function change(game: GameOptions): void {
  if (!app.settings) return
  app.settings = { ...app.settings, game }
  clearTimeout(timer)
  timer = setTimeout(() => void app.change({ game }), 300)
}
</script>

<template>
  <div v-if="app.settings" class="grid gap-7">
    <SettingRow :label="t('defaults.on_play.label')" :help="t('defaults.on_play.help')">
      <UiTabs
        :model-value="app.settings.on_play"
        :options
        :label="t('defaults.on_play.label')"
        role="radiogroup"
        @update:model-value="app.change({ on_play: $event })"
      />
    </SettingRow>
    <SettingRow :label="t('defaults.channel.label')" :help="t('defaults.channel.help')">
      <UiTabs
        :model-value="app.settings.channel"
        :options="channels"
        :label="t('defaults.channel.label')"
        role="radiogroup"
        @update:model-value="app.change({ channel: $event })"
      />
    </SettingRow>
    <SettingRow
      v-for="what in (['options', 'resource_packs'] as const)"
      :key="what"
      :label="t(`defaults.share.${what}`)"
      :help="t(`defaults.share.${what}_help`)"
    >
      <ToggleSwitch
        :model-value="app.settings.share[what]"
        :label="t(`defaults.share.${what}`)"
        @update:model-value="app.change({ share: { ...app.settings.share, [what]: $event } })"
      />
    </SettingRow>
    <SettingRow v-if="app.settings" :label="t('defaults.notices')" :help="t('defaults.notices_help')">
      <ToggleSwitch
        :model-value="app.settings.notices"
        :label="t('defaults.notices')"
        @update:model-value="app.change({ notices: $event })"
      />
    </SettingRow>
    <SettingRow v-if="app.info?.discord" :label="t('defaults.discord')" :help="t('defaults.discord_help')">
      <ToggleSwitch
        :model-value="app.settings.discord"
        :label="t('defaults.discord')"
        @update:model-value="app.change({ discord: $event })"
      />
    </SettingRow>
    <p class="text-soft">{{ t('defaults.help') }}</p>
    <GameOptionsForm :model-value="app.settings.game" @update:model-value="change" />
  </div>
</template>
