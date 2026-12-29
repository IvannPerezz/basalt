<script setup lang="ts">
import { onMounted } from 'vue'

import SignInDialog from './accounts/SignInDialog.vue'
import InstallDialog from './content/InstallDialog.vue'
import CreateDialog from './instance/CreateDialog.vue'
import GameDialog from './instance/GameDialog.vue'
import GroupDialog from './instance/GroupDialog.vue'
import OptionsDialog from './instance/OptionsDialog.vue'
import RemoveDialog from './instance/RemoveDialog.vue'
import AccountPanel from './shell/AccountPanel.vue'
import AppBar from './shell/AppBar.vue'
import PageView from './shell/PageView.vue'
import SideBar from './shell/SideBar.vue'
import { useAccounts } from './stores/accounts'
import { useApp } from './stores/app'
import { useInstances } from './stores/instances'
import ToastList from './ui/ToastList.vue'

onMounted(() => {
  void useInstances().start()
  void useAccounts().load()
  void useApp().load()
})
</script>

<template>
  <RouterView v-if="$route.meta.bare" />
  <template v-else>
    <AppBar />
    <div class="grid h-screen grid-cols-[64px_1fr] lg:grid-cols-[64px_1fr_264px]">
      <SideBar />
      <PageView />
      <AccountPanel class="hidden lg:block" />
    </div>
    <CreateDialog />
    <OptionsDialog />
    <GroupDialog />
    <RemoveDialog />
    <GameDialog />
    <InstallDialog />
    <SignInDialog />
    <ToastList />
  </template>
</template>
