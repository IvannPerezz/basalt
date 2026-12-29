<script setup lang="ts">
import { AppWindow, ArrowLeftRight, Copy, Folder, FolderInput, FolderMinus, FolderOpen, FolderPlus, Package, Play, Settings, Square, Trash2, Wrench } from '@lucide/vue'
import { computed, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { commands, type InstanceView } from '../ipc/bindings'
import { openExport, openGame, openNewGroup, openOptions, openRemove } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import { createShortcut } from './shortcut'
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

/** The groups there are, a new one, and none. */
const group = computed<MenuItem>(() => {
  const { id, group: current } = instance
  const create = () => openNewGroup(id)
  const label = current ? t('group.change') : t('group.add')
  if (!instances.groups.length) return { label, icon: FolderInput, action: create }
  const existing = instances.groups.map((name) => ({
    label: name,
    icon: Folder,
    checked: name === current,
    action: () => void (name !== current && instances.setGroup(id, name)),
  }))
  const leave = { label: t('group.leave'), icon: FolderMinus, action: () => void instances.setGroup(id, null) }
  return {
    label,
    icon: FolderInput,
    items: [
      ...existing,
      { label: t('group.new'), icon: FolderPlus, separated: true, action: create },
      ...(current ? [leave] : []),
    ],
  }
})

const items = computed<MenuItem[]>(() => {
  const { id, activity, pack } = instance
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
    // With a modpack, the pack decides the version.
    ...(pack ? [] : [{ label: t('game.change'), icon: ArrowLeftRight, disabled: !free, action: () => openGame(id) }]),
    group.value,
    { label: t('instance.duplicate'), icon: Copy, disabled: !free, action: () => void duplicate() },
    { label: t('instance.shortcut'), icon: AppWindow, action: () => void createShortcut(id, instance.name) },
    { label: t('pack.export'), icon: Package, disabled: !free, action: () => openExport(id) },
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
