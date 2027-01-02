<script setup lang="ts">
import { onMounted } from 'vue'
import { useI18n } from 'vue-i18n'

import SignInDialog from './accounts/SignInDialog.vue'
import ManualDialog from './content/ManualDialog.vue'
import { loadKey } from './content/sources'
import ExportDialog from './content/ExportDialog.vue'
import InstallDialog from './content/InstallDialog.vue'
import PackDialog from './content/PackDialog.vue'
import CreateDialog from './instance/CreateDialog.vue'
import GameDialog from './instance/GameDialog.vue'
import GroupDialog from './instance/GroupDialog.vue'
import ImportDialog from './instance/ImportDialog.vue'
import OptionsDialog from './instance/OptionsDialog.vue'
import RemoveDialog from './instance/RemoveDialog.vue'
import MissingData from './settings/MissingData.vue'
import SettingsDialog from './settings/SettingsDialog.vue'
import { openSettings } from './shell/dialogs'
import { listenToOpenings } from './shell/openings'
import PluginDialog from './servers/PluginDialog.vue'
import ServerDialog from './servers/ServerDialog.vue'
import AppBar from './shell/AppBar.vue'
import PageView from './shell/PageView.vue'
import SideBar from './shell/SideBar.vue'
import { useAccounts } from './stores/accounts'
import { useApp } from './stores/app'
import { useInstances } from './stores/instances'
import ToastList from './ui/ToastList.vue'
import { notify } from './ui/toasts'

const { t } = useI18n()

async function begin(): Promise<void> {
  const app = useApp()
  await app.load()
  // For screen readers. The window has its own title.
  document.title = app.info?.name ?? ''
  if (!(await app.lookQuietly())) return
  app.announcing = true
  notify(
    'info',
    t('update.new', { version: app.update?.version ?? '' }),
    { label: t('update.see'), run: () => openSettings('about') },
    () => (app.announcing = false),
  )
}
onMounted(() => {
  void useInstances().start()
  void useAccounts().load()
  void begin()
  void loadKey()
  void listenToOpenings()
})
</script>

<template>
  <RouterView v-if="$route.meta.bare" />
  <template v-else>
    <AppBar />
    <div class="grid h-screen grid-rows-[minmax(0,1fr)] grid-cols-[64px_minmax(0,1fr)]">
      <SideBar />
      <PageView />
    </div>
    <SettingsDialog />
    <CreateDialog />
    <ImportDialog />
    <OptionsDialog />
    <GroupDialog />
    <RemoveDialog />
    <GameDialog />
    <InstallDialog />
    <PluginDialog />
    <ServerDialog />
    <PackDialog />
    <ExportDialog />
    <ManualDialog />
    <SignInDialog />
    <MissingData />
    <ToastList />
  </template>
</template>
