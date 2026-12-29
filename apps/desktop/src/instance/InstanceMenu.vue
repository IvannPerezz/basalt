<script setup lang="ts">
import { Copy, FolderOpen, Play, Settings, Square, Trash2, Wrench } from '@lucide/vue'
import { computed, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { commands, type InstanceView } from '../ipc/bindings'
import { openOptions, openRemove } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import { notify } from '../ui/toasts'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'

/** What can be done with an instance. It opens with a button or with the secondary click. */
const { instance } = defineProps<{ instance: InstanceView }>()
defineSlots<{
  default: (props: {
    toggle: () => void
    openAt: (event: MouseEvent) => void
    attrs: Record<string, unknown>
  }) => unknown
}>()

const { t } = useI18n()
const instances = useInstances()
const menu = useTemplateRef('menu')
const openAt = (event: MouseEvent) => void menu.value?.openAt(event)

async function duplicate(): Promise<void> {
  try {
    const copy = await commands.duplicateInstance(
      instance.id,
      t('instance.copy_name', { name: instance.name }),
    )
    notify('success', t('instance.duplicated', { name: copy.name }))
  } catch (error) {
    report(error)
  }
}

const items = computed<MenuItem[]>(() => {
  const { id, activity } = instance
  const free = !activity
  return [
    activity
      ? { label: t('play.stop'), icon: Square, action: () => void instances.stop(id) }
      : { label: t('play.play'), icon: Play, action: () => void instances.play(id) },
    {
      label: t('instance.folder'),
      icon: FolderOpen,
      action: () => void commands.openPlace({ type: 'instance', id }).catch(report),
    },
    { label: t('instance.options'), icon: Settings, action: () => openOptions(id) },
    { label: t('instance.duplicate'), icon: Copy, disabled: !free, action: () => void duplicate() },
    {
      label: t('instance.repair'),
      icon: Wrench,
      disabled: !free,
      action: () => void instances.install(id, true),
    },
    {
      label: t('instance.remove'),
      icon: Trash2,
      danger: true,
      separated: true,
      disabled: !free,
      action: () => openRemove(id),
    },
  ]
})
</script>

<template>
  <UiMenu ref="menu" v-slot="{ toggle, attrs }" :items :label="t('instance.actions', { name: instance.name })">
    <slot :toggle :attrs :open-at="openAt" />
  </UiMenu>
</template>
