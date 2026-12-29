<script setup lang="ts">
import { ArrowLeft, CircleHelp, FolderOpen, Pencil, Server, Trash2 } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { report } from '../errors'
import { commands } from '../ipc/bindings'
import PluginsPanel from '../servers/PluginsPanel.vue'
import { describeServer } from '../servers/software'
import { openServer } from '../shell/dialogs'
import { useServers } from '../stores/servers'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

const { id } = defineProps<{ id: string }>()
const { t } = useI18n()
const router = useRouter()
const servers = useServers()
const server = computed(() => servers.byId(id))
onMounted(() => servers.loaded || servers.load())

const folder = () => commands.openPlace({ type: 'server', id }).catch(report)
/** The panel starts again when what it shows is somewhere else. */
const place = computed(() => [id, server.value?.plugins, server.value?.software].join('|'))
const asking = ref(false)
async function forget(): Promise<void> {
  asking.value = false
  if (await servers.forget(id)) void router.replace({ name: 'servers' })
}
</script>

<template>
  <div class="flex h-full min-h-[480px] flex-col gap-4 p-6">
    <StateMessage v-if="servers.loaded && !server" :icon="CircleHelp" :title="t('plugins.unknown')" :text="t('plugins.unknown_help')">
      <UiButton @click="router.replace({ name: 'servers' })"><ArrowLeft /> {{ t('nav.servers') }}</UiButton>
    </StateMessage>
    <template v-else-if="server">
      <header class="flex flex-wrap items-center gap-4">
        <span class="tile"><Server :size="34" /></span>
        <div class="min-w-48 flex-1">
          <h1 class="truncate text-2xl">{{ server.name }}</h1>
          <p>{{ describeServer(server) }}</p>
          <p class="truncate text-xs text-soft" :title="server.folder">{{ server.folder }}</p>
        </div>
        <div class="flex items-center gap-2">
          <UiButton @click="folder"><FolderOpen /> {{ t('instance.folder') }}</UiButton>
          <UiButton icon :aria-label="t('plugins.edit')" :title="t('plugins.edit')" @click="openServer(id)"><Pencil /></UiButton>
          <UiButton icon :aria-label="t('servers.remove')" :title="t('servers.remove')" @click="asking = true"><Trash2 /></UiButton>
        </div>
      </header>
      <PluginsPanel :key="place" :server class="min-h-0 flex-1" />
      <UiModal v-model:open="asking" :title="t('servers.remove_title', { name: server.name })">
        <p>{{ t('plugins.forget_help') }}</p>
        <template #actions>
          <UiButton autofocus @click="asking = false">{{ t('state.cancel') }}</UiButton>
          <UiButton variant="danger" @click="forget">{{ t('servers.remove') }}</UiButton>
        </template>
      </UiModal>
    </template>
  </div>
</template>

<style scoped>
.tile {
  display: grid;
  width: 72px;
  height: 72px;
  flex: none;
  place-items: center;
  border-radius: var(--r-card);
  background: var(--surface-3);
  color: var(--accent-text);
}
</style>
