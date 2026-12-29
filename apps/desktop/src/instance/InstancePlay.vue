<script setup lang="ts">
import { X } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import type { InstanceView } from '../ipc/bindings'
import { FlipGroup } from '../motion'
import { flyToDownloads } from '../shell/downloads'
import { playState, useInstances } from '../stores/instances'
import PlayButton from '../ui/PlayButton.vue'
import UiButton from '../ui/UiButton.vue'

/** The main button of an instance, connected to it. */
const { instance } = defineProps<{ instance: InstanceView }>()
const { t } = useI18n()
const instances = useInstances()

function install(event: Event): void {
  const place = (event.target as HTMLElement).closest('[data-instance]')
  flyToDownloads(place?.querySelector('[data-icon]'))
  void instances.install(instance.id)
}
</script>

<template>
  <FlipGroup class="flex items-center gap-2">
    <!-- The click arrives before the event of the button, which has no element. -->
    <span class="contents" @click.capture="playState(instance) === 'install' && install($event)">
      <PlayButton
        :state="playState(instance)"
        :progress="instances.progress(instance)"
        @play="instances.play(instance.id)"
        @stop="instances.stop(instance.id)"
      />
    </span>
    <UiButton
      v-if="instance.activity && instance.activity.type !== 'running'"
      icon
      variant="quiet"
      :aria-label="t('state.cancel')"
      @click="instances.stop(instance.id)"
    >
      <X />
    </UiButton>
  </FlipGroup>
</template>
