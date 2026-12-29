<script setup lang="ts">
import { File, Folder, TriangleAlert } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText } from '../errors'
import { useFormat } from '../format'
import { commands, type ExportChoices } from '../ipc/bindings'
import { dialogs } from '../shell/dialogs'
import { useInstances } from '../stores/instances'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StageBox from '../ui/StageBox.vue'
import { notify } from '../ui/toasts'
import ToggleSwitch from '../ui/ToggleSwitch.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

const { t } = useI18n()
const { bytes } = useFormat()
const instances = useInstances()

const id = computed(() => dialogs.export.id)
const choices = ref<ExportChoices>()
const chosen = ref<string[]>([])
const name = ref('')
const version = ref('')
const summary = ref('')
const failure = ref('')
const working = ref(false)

async function load(): Promise<void> {
  const mine = id.value
  choices.value = undefined
  failure.value = ''
  try {
    const found = await commands.exportChoices(mine)
    if (mine !== id.value) return
    choices.value = found
    chosen.value = found.entries.filter((one) => one.usual).map((one) => one.name)
  } catch (error) {
    failure.value = errorText(error)
  }
}
watch(
  () => dialogs.export.open,
  (open) => {
    if (!open) return
    name.value = instances.byId(id.value)?.name ?? ''
    version.value = '1.0.0'
    summary.value = ''
    void load()
  },
)
function choose(entry: string, on: boolean): void {
  chosen.value = on ? [...chosen.value, entry] : chosen.value.filter((one) => one !== entry)
}

async function save(): Promise<void> {
  if (working.value) return
  working.value = true
  failure.value = ''
  try {
    const request = {
      name: name.value,
      version: version.value,
      summary: summary.value.trim() || null,
      entries: chosen.value,
    }
    if (!(await commands.exportPack(id.value, request))) return
    dialogs.export.open = false
    notify('success', t('pack.exported', { name: name.value }))
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    working.value = false
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.export.open" :title="t('pack.export')">
    <form id="export" class="grid gap-4" @submit.prevent="save">
      <div class="grid grid-cols-[minmax(0,1fr)_130px] gap-3">
        <label class="grid grid-cols-1 gap-1.5">
          <span class="font-semibold text-strong">{{ t('instance.name') }}</span>
          <span class="field"><input v-model="name" maxlength="64" required></span>
        </label>
        <label class="grid grid-cols-1 gap-1.5">
          <span class="font-semibold text-strong">{{ t('pack.version') }}</span>
          <span class="field"><input v-model="version" maxlength="64" required></span>
        </label>
      </div>
      <label class="grid grid-cols-1 gap-1.5">
        <span class="font-semibold text-strong">{{ t('pack.summary') }}</span>
        <span class="field"><input v-model="summary" maxlength="300" :placeholder="t('pack.summary_empty')"></span>
      </label>
      <StageBox :stage="choices ? 'choices' : 'loading'">
        <div v-if="choices" class="grid gap-3">
          <ul class="max-h-72 overflow-y-auto pr-1">
            <li v-for="one in choices.entries" :key="one.name">
              <label class="flex items-center gap-3 py-1.5">
                <component :is="one.folder ? Folder : File" :size="18" class="flex-none text-soft" />
                <span class="min-w-0 flex-1 truncate font-semibold text-strong">{{ one.name }}</span>
                <span class="text-xs text-soft tabular-nums">{{ bytes(one.size) }}</span>
                <ToggleSwitch
                  :model-value="chosen.includes(one.name)"
                  :label="one.name"
                  @update:model-value="choose(one.name, $event)"
                />
              </label>
            </li>
          </ul>
          <div v-if="choices.copied.length" class="flex gap-2 text-(--warn-text)">
            <TriangleAlert :size="16" class="mt-0.5 flex-none" />
            <p>{{ t('pack.copied', { names: choices.copied.join(', ') }) }}</p>
          </div>
        </div>
        <div v-else-if="!failure" class="grid gap-2" aria-busy="true">
          <SkeletonBox v-for="i in 4" :key="i" class="h-9" />
        </div>
      </StageBox>
      <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
        {{ failure }} <UiButton v-if="!choices" @click="load">{{ t('state.retry') }}</UiButton>
      </p>
    </form>
    <template #actions>
      <UiButton @click="dialogs.export.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton type="submit" form="export" variant="primary" :disabled="!chosen.length" :loading="working">
        {{ t('pack.save') }}
      </UiButton>
    </template>
  </UiModal>
</template>
