<script setup lang="ts">
import { CircleCheck, ExternalLink, FolderOpen } from '@lucide/vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorCode, errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type ManualFile } from '../ipc/bindings'
import { dialogs } from '../shell/dialogs'
import SkeletonBox from '../ui/SkeletonBox.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

/** Files whose authors only let people download them from their page. The core waits for them. */
const { t } = useI18n()
const { bytes } = useFormat()

const files = ref<ManualFile[]>()
const failure = ref('')
/** Pages that were already opened, so the main button goes on with the next one. */
const visited = ref<ReadonlySet<string>>(new Set())
const pending = computed(() => (files.value ?? []).filter((one) => !one.ready))
const next = computed(() => pending.value.find((one) => one.page && !visited.value.has(one.version)))

let timer: ReturnType<typeof setTimeout> | undefined
let request = 0

function finish(worked: boolean): void {
  request++
  clearTimeout(timer)
  dialogs.manual.open = false
  dialogs.manual.done(worked)
}

async function look(chosen: string[] = []): Promise<void> {
  const mine = request
  clearTimeout(timer)
  try {
    const found = await commands.lookForFiles(chosen)
    if (mine !== request) return
    files.value = found
  } catch (error) {
    console.warn(errorCode(error))
  }
  if (mine === request) wait()
}
function wait(): void {
  clearTimeout(timer)
  if (!files.value) return
  // The last mark is seen before the dialog leaves.
  if (pending.value.length) timer = setTimeout(() => void look(), 1000)
  else timer = setTimeout(() => finish(true), files.value.length ? 700 : 0)
}

async function start(): Promise<void> {
  const mine = ++request
  clearTimeout(timer)
  files.value = undefined
  failure.value = ''
  visited.value = new Set()
  try {
    const found = await commands.waitForFiles(dialogs.manual.versions)
    if (mine !== request) return
    files.value = found
    wait()
  } catch (error) {
    if (mine === request) failure.value = errorText(error)
  }
}
watch(
  () => dialogs.manual.open,
  (open) => {
    if (open) void start()
    // Closed in any other way.
    else if (request) finish(false)
  },
)
onBeforeUnmount(() => clearTimeout(timer))

function visit(file: ManualFile): void {
  if (!file.page) return
  visited.value = new Set([...visited.value, file.version])
  commands.openPlace({ type: 'page', url: file.page }).catch(report)
}
async function choose(): Promise<void> {
  try {
    const chosen = await commands.choose('content')
    if (chosen.length) await look(chosen)
  } catch (error) {
    report(error)
  }
}
</script>

<template>
  <UiModal v-model:open="dialogs.manual.open" :title="t('manual.title')">
    <p v-if="failure" role="alert" class="flex items-center gap-3 text-(--danger-text)">
      {{ failure }} <UiButton @click="start">{{ t('state.retry') }}</UiButton>
    </p>
    <div v-else class="grid gap-3">
      <p>{{ t('manual.explain') }}</p>
      <div v-if="!files" class="grid gap-2" aria-busy="true"><SkeletonBox v-for="i in 2" :key="i" class="h-14" /></div>
      <ul v-else class="files">
        <li v-for="one in files" :key="one.version" class="file" :class="{ ready: one.ready }">
          <div class="min-w-0 flex-1">
            <p class="truncate font-semibold text-strong">{{ one.title }}</p>
            <p class="truncate text-xs text-soft" :title="one.file">{{ one.file }} · {{ bytes(one.size) }}</p>
          </div>
          <span v-if="one.ready" class="found"><CircleCheck :size="18" /> {{ t('manual.ready') }}</span>
          <UiButton v-else-if="one.page" :aria-label="t('manual.open_of', { name: one.title })" @click="visit(one)">
            <ExternalLink /> {{ t('manual.open') }}
          </UiButton>
        </li>
      </ul>
      <p v-if="files && files.length > 1" class="text-soft tabular-nums" aria-live="polite">
        {{ t('manual.count', { count: files.length - pending.length, total: files.length }) }}
      </p>
    </div>
    <template #actions>
      <UiButton class="mr-auto" :disabled="!pending.length" @click="choose"><FolderOpen /> {{ t('manual.choose') }}</UiButton>
      <UiButton @click="dialogs.manual.open = false">{{ t('state.cancel') }}</UiButton>
      <UiButton v-if="pending.length > 1" variant="primary" :disabled="!next" @click="next && visit(next)">
        {{ t('manual.next') }}
      </UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.files {
  display: grid;
  max-height: 300px;
  gap: 8px;
  overflow-y: auto;
}
.file {
  display: flex;
  min-height: 58px;
  align-items: center;
  gap: 12px;
  border-radius: var(--r-card);
  padding: 9px 10px 9px 14px;
  background: var(--plain);
  transition: background-color 0.2s;
}
.file.ready {
  background: color-mix(in srgb, var(--good-text) 12%, transparent);
}
.found {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-right: 8px;
  color: var(--good-text);
  font-weight: 600;
  animation: found 0.35s cubic-bezier(0.3, 1.5, 0.5, 1);
}
@keyframes found {
  from {
    opacity: 0;
    scale: 0.6;
  }
}
@media (prefers-reduced-motion: reduce) {
  .found {
    animation: none;
  }
}
</style>
