<script setup lang="ts">
import { FileX } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { useFormat } from '../format'
import { commands, type ContentVersion } from '../ipc/bindings'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import { releases } from './changes'
import LoaderPill from './LoaderPill.vue'
import { platformsOf } from './platforms'
import RichText from './RichText.vue'

/** What changes in each version of a project, newest first. */
const { versions } = defineProps<{ versions: readonly ContentVersion[] }>()
const { t } = useI18n()
const { since } = useFormat()

const STEP = 20
const changes = ref(new Map<string, string>())
const loading = ref(false)
const failure = ref<unknown>()
const shown = computed(() => releases(versions, changes.value))

async function more(): Promise<void> {
  const next = versions.filter((one) => !changes.value.has(one.id)).slice(0, STEP)
  if (!next.length || loading.value) return
  loading.value = true
  failure.value = undefined
  try {
    const found = new Map((await commands.projectChanges(next.map((one) => one.id))).map((one) => [one.id, one.changelog]))
    changes.value = new Map([...changes.value, ...next.map((one) => [one.id, found.get(one.id) ?? ''] as const)])
  } catch (error) {
    failure.value = error
  } finally {
    loading.value = false
  }
}
watch(() => versions, more, { immediate: true })
</script>

<template>
  <div class="grid grid-cols-1 gap-2">
    <StateMessage v-if="!versions.length" :icon="FileX" :title="t('project.no_versions')" text="" />
    <article v-for="one in shown" :key="one.version.id" class="changes">
      <header class="flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <i class="channel" :class="one.version.channel" :title="t(`channel.${one.version.channel}`)" />
        <h2 class="min-w-0 truncate text-base">{{ one.version.number }}</h2>
        <span v-if="one.others" class="text-xs text-soft">{{ t('project.other_files', { count: one.others }, one.others) }}</span>
        <span class="ml-auto text-xs text-soft">{{ since(one.version.published) }}</span>
      </header>
      <ul v-if="platformsOf(one.loaders).length" class="mt-2 flex flex-wrap gap-1.5">
        <li v-for="platform in platformsOf(one.loaders)" :key="platform.name" class="inline-flex"><LoaderPill :platform /></li>
      </ul>
      <RichText v-if="one.html" class="mt-3" :html="one.html" />
      <p v-else class="mt-3 text-soft">{{ t('project.no_changes') }}</p>
    </article>
    <template v-if="loading"><SkeletonBox v-for="i in shown.length ? 1 : 4" :key="i" class="h-24" /></template>
    <StateMessage v-else-if="failure" alert :icon="FileX" :title="t('state.failed')" :text="errorText(failure)">
      <UiButton @click="more">{{ t('state.retry') }}</UiButton>
    </StateMessage>
    <UiButton v-else-if="changes.size < versions.length" class="mt-1 justify-self-center" @click="more">
      {{ t('project.more') }}
    </UiButton>
  </div>
</template>

<style scoped>
.changes {
  min-width: 0;
  border-radius: var(--r-card);
  padding: 14px 18px 16px;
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
</style>
