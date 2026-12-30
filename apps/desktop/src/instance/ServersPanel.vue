<script setup lang="ts">
import { AppWindow, Copy, Ellipsis, Pencil, Play, Plus, RefreshCw, SearchX, Server as ServerIcon, Trash2 } from '@lucide/vue'
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type InstanceView, type Server, type ServerStatus } from '../ipc/bindings'
import { useInstances } from '../stores/instances'
import { notify } from '../ui/toasts'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiMenu, { type MenuItem } from '../ui/UiMenu.vue'
import UiModal from '../ui/UiModal.vue'
import PlaceRow from './PlaceRow.vue'
import { createShortcut } from './shortcut'

const { instance } = defineProps<{ instance: InstanceView }>()
const { t, n } = useI18n()
const instances = useInstances()

const servers = ref<Server[]>()
const failure = ref('')
const busy = computed(() => Boolean(instance.activity))
/** By address. `null` if it does not answer. */
const states = reactive(new Map<string, ServerStatus | null>())

async function look(address: string): Promise<void> {
  states.delete(address)
  states.set(address, await commands.serverStatus(address).catch(() => null))
}
function show(list: Server[]): void {
  servers.value = list
  for (const { address } of list) if (!states.has(address)) void look(address)
}
async function load(): Promise<void> {
  try {
    show(await commands.servers(instance.id))
    failure.value = ''
  } catch (error) {
    failure.value = errorText(error)
  }
}
function again(): void {
  states.clear()
  void load()
}
onMounted(load)
// The game writes the list when the player changes it.
watch(busy, (now) => now || void load())

const about = ({ address }: Server) => {
  const state = states.get(address)
  if (state === undefined) return t('servers.asking')
  if (!state) return t('servers.offline')
  const players = t('servers.players', { online: n(state.online), max: n(state.max) })
  return [players, `${n(state.ping_ms)} ms`, state.version].filter(Boolean).join(' · ')
}

/** The one being edited, or none to add another. */
const editing = ref<Server>()
const open = ref(false)
const saving = ref(false)
const problem = ref('')
const form = reactive({ name: '', address: '' })
function edit(server?: Server): void {
  editing.value = server
  form.name = server?.name ?? ''
  form.address = server?.address ?? ''
  problem.value = ''
  open.value = true
}
const place = ({ index, address }: Server) => ({ index, address })
async function save(): Promise<void> {
  saving.value = true
  problem.value = ''
  try {
    const which = editing.value ? place(editing.value) : null
    show(await commands.saveServer(instance.id, which, form.name, form.address))
    open.value = false
  } catch (error) {
    problem.value = errorText(error)
  } finally {
    saving.value = false
  }
}

const removing = ref<Server>()
const asking = ref(false)
async function remove(): Promise<void> {
  if (!removing.value) return
  try {
    show(await commands.removeServer(instance.id, place(removing.value)))
  } catch (error) {
    report(error)
    void load()
  }
  asking.value = false
}
async function copy(address: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(address)
    notify('success', t('servers.copied'))
  } catch (error) {
    report(error)
  }
}

const actions = (server: Server): MenuItem[] => [
  { label: t('servers.copy'), icon: Copy, action: () => void copy(server.address) },
  {
    label: t('instance.shortcut'),
    icon: AppWindow,
    action: () =>
      void createShortcut(instance.id, server.name || server.address, { type: 'server', address: server.address }),
  },
  { label: t('servers.edit'), icon: Pencil, disabled: busy.value, action: () => edit(server) },
  {
    label: t('servers.remove'),
    icon: Trash2,
    danger: true,
    separated: true,
    disabled: busy.value,
    action: () => {
      removing.value = server
      asking.value = true
    },
  },
]
</script>

<template>
  <section class="flex min-h-0 flex-col gap-3" :aria-label="t('servers.title')">
    <div class="flex justify-end gap-2">
      <UiButton icon :aria-label="t('servers.again')" :title="t('servers.again')" @click="again"><RefreshCw /></UiButton>
      <UiButton :disabled="busy" @click="edit()"><Plus /> {{ t('servers.add') }}</UiButton>
    </div>
    <div class="places">
      <StateMessage v-if="failure" fill alert :icon="SearchX" :title="t('state.failed')" :text="failure">
        <UiButton @click="load">{{ t('state.retry') }}</UiButton>
      </StateMessage>
      <div v-else-if="!servers" class="grid gap-2 p-3" aria-busy="true">
        <SkeletonBox v-for="i in 3" :key="i" class="h-14" />
      </div>
      <StateMessage v-else-if="!servers.length" fill :icon="ServerIcon" :title="t('servers.empty')" :text="t('servers.empty_help')" />
      <ul v-else>
        <PlaceRow
          v-for="server in servers"
          :key="`${server.index}/${server.address}`"
          :icon="states.get(server.address)?.icon ?? server.icon"
          :fallback="ServerIcon"
          :title="server.name || server.address"
        >
          <p v-if="states.get(server.address)?.motd" class="truncate">{{ states.get(server.address)?.motd }}</p>
          <p class="truncate" :class="{ 'text-(--warn-text)': states.get(server.address) === null }">{{ about(server) }}</p>
          <template #actions>
            <UiButton
              :disabled="busy"
              :aria-label="t('servers.play', { name: server.name || server.address })"
              @click="instances.play(instance.id, { type: 'server', address: server.address })"
            >
              <Play /> {{ t('play.play') }}
            </UiButton>
            <UiMenu v-slot="{ toggle, attrs }" :items="actions(server)" :label="t('instance.actions', { name: server.name })">
              <UiButton icon variant="quiet" v-bind="attrs" :aria-label="t('instance.actions', { name: server.name })" @click="toggle">
                <Ellipsis />
              </UiButton>
            </UiMenu>
          </template>
        </PlaceRow>
      </ul>
    </div>

    <UiModal v-model:open="open" :title="t(editing ? 'servers.edit' : 'servers.add')">
      <form id="server" class="grid gap-4" @submit.prevent="save">
        <label class="grid gap-1.5">
          <span class="font-semibold text-strong">{{ t('servers.address') }}</span>
          <span class="field">
            <input v-model="form.address" autofocus required maxlength="260" spellcheck="false" placeholder="play.example.com">
          </span>
        </label>
        <label class="grid gap-1.5">
          <span class="font-semibold text-strong">{{ t('servers.name') }}</span>
          <span class="field"><input v-model="form.name" maxlength="128" :placeholder="form.address"></span>
        </label>
        <p v-if="problem" role="alert" class="text-(--danger-text)">{{ problem }}</p>
      </form>
      <template #actions>
        <UiButton @click="open = false">{{ t('state.cancel') }}</UiButton>
        <UiButton type="submit" form="server" variant="primary" :disabled="!form.address.trim()" :loading="saving">
          {{ t('state.save') }}
        </UiButton>
      </template>
    </UiModal>
    <UiModal v-model:open="asking" :title="t('servers.remove_title', { name: removing?.name || removing?.address || '' })">
      <p>{{ t('servers.remove_help') }}</p>
      <template #actions>
        <UiButton autofocus @click="asking = false">{{ t('state.cancel') }}</UiButton>
        <UiButton variant="danger" @click="remove">{{ t('servers.remove') }}</UiButton>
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
