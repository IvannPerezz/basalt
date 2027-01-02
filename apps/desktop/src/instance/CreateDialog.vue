<script setup lang="ts">
import { Compass, FileArchive } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { errorText, report } from '../errors'
import { commands } from '../ipc/bindings'
import { dialogs, openPack } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import StageBox from '../ui/StageBox.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'
import IconPicker from './IconPicker.vue'
import { loaderNames } from './loaders'
import OtherLaunchers from './OtherLaunchers.vue'
import { useOthers } from './others'
import VersionFields from './VersionFields.vue'
import { useVersions } from './versions'

const { t } = useI18n()
const router = useRouter()
const instances = useInstances()

const from = ref<'nothing' | 'pack' | 'other'>('nothing')
const ways = computed(() =>
  (['nothing', 'pack', 'other'] as const).map((value) => ({ value, label: t(`create.from.${value}`) })),
)
const name = ref('')
const icon = ref<string | null>(null)
const versions = useVersions()
const { loader, game, loaderVersion, failure, ready, load } = versions
const creating = ref(false)
const others = useOthers(true)
const { step, chosen, ready: canGoOn } = others

const suggested = computed(() => `${loaderNames[loader.value]} ${game.value}`.trim())
watch(
  () => dialogs.create,
  (open) => {
    if (!open) return
    from.value = 'nothing'
    name.value = ''
    icon.value = null
    failure.value = ''
    if (!ready.value) load()
  },
)
watch(from, (way) => way === 'other' && void others.start())

async function create(): Promise<void> {
  if (!ready.value || creating.value) return
  creating.value = true
  failure.value = ''
  try {
    const { id } = await instances.create({
      name: name.value.trim() || suggested.value,
      icon: icon.value,
      game: game.value,
      loader: loader.value === 'vanilla' ? null : { kind: loader.value, version: loaderVersion.value },
    })
    dialogs.create = false
    void instances.install(id)
    await router.push({ name: 'instance', params: { id } })
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    creating.value = false
  }
}

function discover(): void {
  dialogs.create = false
  void router.push({ name: 'discover', params: { kind: 'modpack' } })
}
async function open(): Promise<void> {
  try {
    const [file] = await commands.choose('pack')
    if (!file) return
    dialogs.create = false
    openPack({ file })
  } catch (error) {
    report(error)
  }
}
function bring(): void {
  others.bring()
  dialogs.create = false
  void router.push({ name: 'library' })
}
</script>

<template>
  <UiModal v-model:open="dialogs.create" :title="t('create.title')" :origin="dialogs.origin">
    <UiTabs v-model="from" :options="ways" :label="t('create.from.label')" role="radiogroup" separate class="mb-4" />
    <StageBox :stage="from">
      <form v-if="from === 'nothing'" id="create" class="grid gap-4" @submit.prevent="create">
        <div class="flex items-center gap-4">
          <IconPicker v-model="icon" :name="name || suggested" />
          <label class="grid flex-1 gap-1.5">
            <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
            <span class="field">
              <input v-model="name" autofocus maxlength="64" :placeholder="suggested">
            </span>
          </label>
        </div>
        <VersionFields :versions />
        <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
          {{ failure }}
          <UiButton @click="load">{{ t('state.retry') }}</UiButton>
        </p>
      </form>
      <div v-else-if="from === 'pack'" class="grid grid-cols-2 gap-3">
        <button type="button" class="way" @click="discover">
          <Compass :size="26" /> {{ t('create.discover') }}
        </button>
        <button type="button" class="way" @click="open">
          <FileArchive :size="26" /> {{ t('create.open') }}
        </button>
      </div>
      <OtherLaunchers v-else :others anywhere />
    </StageBox>
    <template #actions>
      <UiButton v-if="from === 'other' && step === 'which'" @click="step = 'from'">{{ t('other.back') }}</UiButton>
      <UiButton v-else @click="dialogs.create = false">{{ t('state.cancel') }}</UiButton>
      <UiButton v-if="from === 'nothing'" type="submit" form="create" variant="primary" :disabled="!ready" :loading="creating">
        {{ t('create.confirm') }}
      </UiButton>
      <template v-else-if="from === 'other'">
        <UiButton v-if="step === 'from'" variant="primary" :disabled="!canGoOn" @click="others.goOn">{{ t('other.next') }}</UiButton>
        <UiButton v-else variant="primary" :disabled="!canGoOn" @click="bring">{{ t('other.bring', chosen.length) }}</UiButton>
      </template>
    </template>
  </UiModal>
</template>

<style scoped>
.way {
  display: grid;
  justify-items: center;
  gap: 10px;
  border-radius: var(--r-card);
  padding: 26px 14px;
  background: var(--plain);
  color: var(--text-strong);
  font-weight: 600;
  transition: background-color 0.15s;
}
.way:hover {
  background: var(--plain-hover);
}
</style>
