<script setup lang="ts">
import { Camera, SearchX } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type InstanceView, type Screenshot } from '../ipc/bindings'
import { FlipGroup } from '../motion'
import { useInstances } from '../stores/instances'
import { notify } from '../ui/toasts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import PictureViewer from './PictureViewer.vue'
import ScreenshotCard from './ScreenshotCard.vue'

/** Pictures taken in an instance, or in all of them. */
const { instance } = defineProps<{ instance?: InstanceView }>()
const { t } = useI18n()
const { date } = useFormat()
const instances = useInstances()

const shots = ref<Screenshot[]>()
const failure = ref('')
const key = ({ instance: from, name }: Screenshot) => `${from}/${name}`

async function load(): Promise<void> {
  try {
    shots.value = await commands.screenshots(instance?.id ?? null)
    failure.value = ''
  } catch (error) {
    failure.value = errorText(error)
  }
}
const refresh = () => void load()
onMounted(() => {
  refresh()
  addEventListener('focus', refresh)
})
onBeforeUnmount(() => removeEventListener('focus', refresh))
watch(() => instance?.activity, (now) => now || refresh())

const label = (shot: Screenshot) => {
  const when = date.value(shot.modified)
  return instance ? when : `${instances.byId(shot.instance)?.name ?? ''} · ${when}`
}

const shown = ref<Screenshot>()
const viewing = ref(false)
const origin = ref<HTMLElement | null>(null)
const path = computed(() => (shown.value ? `screenshots/${shown.value.name}` : ''))
function view(shot: Screenshot, event: MouseEvent): void {
  origin.value = event.currentTarget as HTMLElement
  shown.value = shot
  viewing.value = true
}
function step(by: number): void {
  const list = shots.value ?? []
  const now = list.findIndex((shot) => shown.value && key(shot) === key(shown.value))
  shown.value = list[(now + by + list.length) % list.length] ?? shown.value
  // It closes towards its center: the picture is no longer the one that opened it.
  origin.value = null
}

const asking = ref(false)
const deleting = ref(false)
function ask(): void {
  viewing.value = false
  asking.value = true
}
async function remove(): Promise<void> {
  if (!shown.value) return
  deleting.value = true
  try {
    await commands.deleteFile(shown.value.instance, path.value)
    notify('success', t('screenshots.removed'))
  } catch (error) {
    report(error)
  }
  asking.value = false
  deleting.value = false
  await load()
}
</script>

<template>
  <section class="overflow-x-hidden overflow-y-auto" :aria-label="t('screenshots.title')">
    <StateMessage v-if="failure" class="flex-1" fill alert :icon="SearchX" :title="t('state.failed')" :text="failure">
      <UiButton @click="load">{{ t('state.retry') }}</UiButton>
    </StateMessage>
    <div v-else-if="!shots" class="shots" aria-busy="true">
      <SkeletonBox v-for="i in 6" :key="i" class="aspect-video" />
    </div>
    <StateMessage v-else-if="!shots.length" class="flex-1" fill :icon="Camera" :title="t('screenshots.empty')" :text="t('screenshots.empty_help')" />
    <FlipGroup v-else class="shots">
      <ScreenshotCard v-for="shot in shots" :key="key(shot)" :shot :label="label(shot)" @click="view(shot, $event)" />
    </FlipGroup>

    <PictureViewer
      v-model:open="viewing"
      :instance="shown?.instance ?? ''"
      :path
      :title="shown ? label(shown) : ''"
      :origin
      :many="(shots?.length ?? 0) > 1"
      removable
      @step="step"
      @remove="ask"
    />
    <UiModal v-model:open="asking" :title="t('screenshots.remove_title')">
      <p>{{ t('files.remove_help') }}</p>
      <template #actions>
        <UiButton autofocus @click="asking = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="danger" :loading="deleting" @click="remove">{{ t('files.remove') }}</UiButton>
      </template>
    </UiModal>
  </section>
</template>

<style scoped>
.shots {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
}
</style>
