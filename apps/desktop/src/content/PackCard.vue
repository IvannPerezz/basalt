<script setup lang="ts">
import { ArrowUp, Ellipsis, ExternalLink, FileUp, ListRestart, Unlink } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorCode, report } from '../errors'
import { commands, type ContentVersion, type InstanceView, type PackLink } from '../ipc/bindings'
import { openPack } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import { sourceOf } from './sources'
import ProjectIcon from './ProjectIcon.vue'

/** Modpack of an instance. */
const { instance, pack } = defineProps<{ instance: InstanceView; pack: PackLink }>()
const { t } = useI18n()
const router = useRouter()
const instances = useInstances()

const update = ref<ContentVersion | null>(null)
const leaving = ref(false)
const project = computed(() => {
  const { project: id, title, icon_url = null } = pack
  return id ? { id, title, icon_url } : undefined
})

watch(
  () => [instance.id, pack.version],
  async ([id]) => {
    update.value = null
    try {
      const found = await commands.packUpdate(id ?? '')
      if (id === instance.id) update.value = found
    } catch (error) {
      // It is only a hint: without connection there is none.
      console.warn(errorCode(error))
    }
  },
  { immediate: true },
)

function see(tab: string): void {
  void router.push({
    name: 'project',
    params: { source: sourceOf(project.value?.id ?? ''), id: project.value?.id ?? '' },
    query: { instance: instance.id, tab },
  })
}
async function fromFile(): Promise<void> {
  try {
    const [file] = await commands.choose('pack')
    if (file) openPack({ file, instance: instance.id })
  } catch (error) {
    report(error)
  }
}
function unlink(): void {
  leaving.value = false
  void instances.attempt(commands.unlinkPack(instance.id))
}
const items = computed<MenuItem[]>(() => {
  const busy = Boolean(instance.activity)
  const own: MenuItem[] = project.value
    ? [
        { label: t('content.page'), icon: ExternalLink, action: () => see('about') },
        { label: t('content.other_version'), icon: ListRestart, action: () => see('versions') },
      ]
    : []
  return [
    ...own,
    { label: t('pack.from_file'), icon: FileUp, disabled: busy, action: () => void fromFile() },
    { label: t('pack.unlink'), icon: Unlink, separated: true, disabled: busy, action: () => (leaving.value = true) },
  ]
})
</script>

<template>
  <section class="pack" :aria-label="t('pack.one')">
    <ProjectIcon :url="pack.icon_url" :size="36" />
    <p class="min-w-0 flex-1 truncate">
      <strong class="font-semibold text-strong">{{ pack.title === instance.name ? t('pack.one') : pack.title }}</strong>
      <span class="ml-2 text-xs text-soft">{{ pack.number }}</span>
    </p>
    <UiButton
      v-if="update"
      :disabled="Boolean(instance.activity)"
      @click="openPack({ version: update.id, instance: instance.id, ...(project && { project }) })"
    >
      <ArrowUp /> {{ t('pack.update_to', { version: update.number }) }}
    </UiButton>
    <UiMenu v-slot="{ toggle, attrs }" :items :label="t('instance.actions', { name: pack.title })">
      <UiButton icon variant="quiet" v-bind="attrs" :aria-label="t('instance.actions', { name: pack.title })" @click="toggle">
        <Ellipsis />
      </UiButton>
    </UiMenu>
    <UiModal v-model:open="leaving" :title="t('pack.unlink_title', { name: pack.title })">
      <p>{{ t('pack.unlink_help') }}</p>
      <template #actions>
        <UiButton @click="leaving = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="primary" @click="unlink">{{ t('pack.unlink') }}</UiButton>
      </template>
    </UiModal>
  </section>
</template>

<style scoped>
.pack {
  display: flex;
  align-items: center;
  gap: 12px;
  border-radius: var(--r-card);
  padding: 8px 10px 8px 14px;
  background: var(--surface-2);
}
</style>
