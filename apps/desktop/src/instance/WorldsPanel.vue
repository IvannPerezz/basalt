<script setup lang="ts">
import { AppWindow, Archive, Earth, Ellipsis, FolderOpen, Play, SearchX, Trash2 } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type InstanceView, type World, type Worlds } from '../ipc/bindings'
import { useInstances } from '../stores/instances'
import { notify } from '../ui/toasts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import BackupsDialog from './BackupsDialog.vue'
import PlaceRow from './PlaceRow.vue'
import { createShortcut } from './shortcut'

const { instance } = defineProps<{ instance: InstanceView }>()
const { t } = useI18n()
const { ago } = useFormat()
const instances = useInstances()

const worlds = ref<Worlds>()
const failure = ref('')
const copying = ref('')
const removing = ref<World>()
const asking = ref(false)
const deleting = ref(false)
const busy = computed(() => Boolean(instance.activity) || copying.value !== '')

async function load(): Promise<void> {
  try {
    worlds.value = await commands.worldList(instance.id)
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
watch(() => instance.activity, (now) => now || refresh())

const about = (world: World) =>
  [
    world.mode && t(`worlds.mode.${world.mode}`),
    world.version,
    world.last_played && ago(world.last_played),
    world.name !== world.folder && world.folder,
  ]
    .filter(Boolean)
    .join(' · ')

async function backUp({ folder }: World): Promise<void> {
  copying.value = folder
  try {
    notify('success', t('worlds.backed_up', { file: await commands.backUpWorld(instance.id, folder) }))
  } catch (error) {
    report(error)
  } finally {
    copying.value = ''
  }
}
async function remove(): Promise<void> {
  if (!removing.value) return
  deleting.value = true
  if (await instances.attempt(commands.deleteWorld(instance.id, removing.value.folder))) {
    asking.value = false
    notify('success', t('worlds.removed', { name: removing.value.name }))
    await load()
  }
  deleting.value = false
}
const backups = ref(false)
const folder = () => commands.openPlace({ type: 'instance', id: instance.id }).catch(report)

const actions = (world: World): MenuItem[] => [
  { label: t('worlds.back_up'), icon: Archive, disabled: busy.value, action: () => void backUp(world) },
  ...(worlds.value?.direct
    ? [
        {
          label: t('instance.shortcut'),
          icon: AppWindow,
          action: () => void createShortcut(instance.id, world.name, { type: 'world', folder: world.folder }),
        },
      ]
    : []),
  {
    label: t('worlds.remove'),
    icon: Trash2,
    danger: true,
    separated: true,
    disabled: busy.value,
    action: () => {
      removing.value = world
      asking.value = true
    },
  },
]
</script>

<template>
  <section class="flex min-h-0 flex-col gap-3" :aria-label="t('worlds.title')">
    <div class="flex justify-end gap-2">
      <UiButton icon :aria-label="t('instance.folder')" :title="t('instance.folder')" @click="folder"><FolderOpen /></UiButton>
      <UiButton @click="backups = true"><Archive /> {{ t('worlds.backups') }}</UiButton>
    </div>
    <div class="places">
      <StateMessage v-if="failure" fill alert :icon="SearchX" :title="t('state.failed')" :text="failure">
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </StateMessage>
      <div v-else-if="!worlds" class="grid gap-2 p-3" aria-busy="true">
        <SkeletonBox v-for="i in 3" :key="i" class="h-14" />
      </div>
      <StateMessage v-else-if="!worlds.list.length" fill :icon="Earth" :title="t('worlds.empty')" :text="t('worlds.empty_help')" />
      <ul v-else>
        <PlaceRow v-for="world in worlds.list" :key="world.folder" :icon="world.icon" :fallback="Earth" :title="world.name">
          {{ about(world) }}
          <template #actions>
            <UiButton
              v-if="worlds.direct"
              :disabled="busy"
              :aria-label="t('worlds.play', { name: world.name })"
              @click="instances.play(instance.id, { type: 'world', folder: world.folder })"
            >
              <Play /> {{ t('play.play') }}
            </UiButton>
            <UiMenu v-slot="{ toggle, attrs }" :items="actions(world)" :label="t('instance.actions', { name: world.name })">
              <UiButton
                icon
                variant="quiet"
                v-bind="attrs"
                :loading="copying === world.folder"
                :aria-label="t('instance.actions', { name: world.name })"
                @click="toggle"
              >
                <Ellipsis />
              </UiButton>
            </UiMenu>
          </template>
        </PlaceRow>
      </ul>
    </div>
    <BackupsDialog v-model:open="backups" :instance="instance.id" :busy @restored="load" />
    <UiModal v-model:open="asking" :title="t('worlds.remove_title', { name: removing?.name ?? '' })">
      <p>{{ t('worlds.remove_help') }}</p>
      <template #actions>
        <UiButton autofocus @click="asking = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="danger" :loading="deleting" @click="remove">{{ t('worlds.remove') }}</UiButton>
      </template>
    </UiModal>
  </section>
</template>

<style scoped>
.places {
  min-height: 0;
  flex: 1;
  overflow: hidden auto;
  border-radius: var(--r-card);
  background: var(--surface-2);
}
</style>
