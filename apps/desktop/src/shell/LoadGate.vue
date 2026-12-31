<script setup lang="ts">
import { CircleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { useInstances } from '../stores/instances'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'

/** Shows its content when the instances are known. */
const { t } = useI18n()
const instances = useInstances()
const failure = computed(() => (instances.failure ? errorText(instances.failure) : ''))
</script>

<template>
  <StateMessage v-if="failure" alert class="flex-1 content-center" :icon="CircleAlert" :title="t('state.failed')" :text="failure">
    <UiButton @click="instances.load()">{{ t('state.retry') }}</UiButton>
  </StateMessage>
  <div v-else-if="!instances.loaded" class="grid gap-3" :aria-label="t('state.loading')" role="status">
    <SkeletonBox class="h-28" />
    <SkeletonBox class="h-20" />
    <SkeletonBox class="h-20" />
  </div>
  <slot v-else />
</template>
