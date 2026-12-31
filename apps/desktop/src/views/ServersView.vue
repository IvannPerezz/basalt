<script setup lang="ts">
import { CircleAlert, Plus, Server } from '@lucide/vue'
import { onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorText } from '../errors'
import { FlipGroup } from '../motion'
import { describeServer } from '../servers/software'
import { openServer } from '../shell/dialogs'
import { useServers } from '../stores/servers'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'

/** Folders of servers, to manage their plugins. */
const { t } = useI18n()
const router = useRouter()
const servers = useServers()
onMounted(servers.load)
const add = () => openServer('', (id) => void router.push({ name: 'server', params: { id } }))
</script>

<template>
  <div class="mx-auto flex min-h-full max-w-5xl flex-col gap-5 p-6">
    <header class="flex items-center justify-between gap-4">
      <h1 class="text-xl">{{ t('nav.servers') }}</h1>
      <UiButton variant="primary" @click="add"><Plus /> {{ t('plugins.add') }}</UiButton>
    </header>
    <StateMessage v-if="servers.failure" alert class="flex-1 content-center" :icon="CircleAlert" :title="t('state.failed')" :text="errorText(servers.failure)">
      <UiButton @click="servers.load">{{ t('state.retry') }}</UiButton>
    </StateMessage>
    <div v-else-if="!servers.loaded" class="grid gap-3" aria-busy="true"><SkeletonBox v-for="i in 2" :key="i" class="h-20" /></div>
    <StateMessage v-else-if="!servers.list.length" class="flex-1 content-center" :icon="Server" :title="t('servers.empty')" :text="t('plugins.none_help')" />
    <FlipGroup v-else class="grid grid-cols-[repeat(auto-fill,minmax(min(300px,100%),1fr))] gap-3">
      <RouterLink
        v-for="server in servers.list"
        :key="server.id"
        class="server"
        draggable="false"
        :to="{ name: 'server', params: { id: server.id } }"
      >
        <span class="tile"><Server :size="24" /></span>
        <span class="min-w-0">
          <strong class="block truncate text-[15px] text-strong">{{ server.name }}</strong>
          <span class="block truncate">{{ describeServer(server) }}</span>
          <span class="block truncate text-xs text-soft" :title="server.folder">{{ server.folder }}</span>
        </span>
      </RouterLink>
    </FlipGroup>
  </div>
</template>

<style scoped>
.server {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 14px;
  border-radius: var(--r-card);
  padding: 14px;
  background: var(--surface-3);
}
.server:hover {
  background: var(--surface-4);
}
.tile {
  display: grid;
  width: 52px;
  height: 52px;
  flex: none;
  place-items: center;
  border-radius: var(--r-item);
  background: var(--plain);
  color: var(--accent-text);
}
</style>
