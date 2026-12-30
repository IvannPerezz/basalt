<script setup lang="ts">
import { Copy, FolderOpen, Search, Share2, TextSearch } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { useFormat } from '../format'
import { commands, type InstanceView, type Level, type LogFile } from '../ipc/bindings'
import { FlipGroup } from '../motion'
import { notify } from '../ui/toasts'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'
import UiChip from '../ui/UiChip.vue'
import UiSelect from '../ui/UiSelect.vue'
import VirtualList from '../ui/VirtualList.vue'
import ShareLogDialog from './ShareLogDialog.vue'
import { append, filterRows, LEVELS, toRows, wanted, type Row } from './logs'

const { instance } = defineProps<{ instance: InstanceView }>()
const { t, locale } = useI18n()
const { date } = useFormat()

const LIVE = 'live'
const ROW = 19
const PERIOD = 250

const files = ref<LogFile[]>([])
const source = ref<string>(LIVE)
const rows = shallowRef<Row[]>([])
const skipped = ref(false)
const failure = ref('')
const search = ref('')
const levels = ref<ReadonlySet<Level>>(new Set(LEVELS))
const list = useTemplateRef('list')
/** New lines move the view only if the end was visible. */
let following = true
let next = 0
let timer: ReturnType<typeof setTimeout> | undefined
/** Changes with the source, so late answers of the previous one are ignored. */
let session = 0

const active = computed(
  () => instance.activity?.type === 'running' || instance.activity?.type === 'starting',
)
const key = ({ kind, name }: Pick<LogFile, 'kind' | 'name'>) => `${kind}/${name}`
const sources = computed(() => [
  { value: LIVE, label: t(active.value ? 'logs.live' : 'logs.last') },
  ...files.value.map((file) => ({
    value: key(file),
    label: file.kind === 'crash_report' ? t('logs.crash', { date: date.value(file.modified) }) : file.name,
  })),
])
const shown = computed(() => filterRows(rows.value, levels.value, search.value))
const clock = computed(() => {
  const format = new Intl.DateTimeFormat(locale.value, { timeStyle: 'medium' })
  return (time: number | null) => (time === null ? '' : format.format(time))
})

async function listFiles(): Promise<void> {
  try {
    files.value = await commands.logs(instance.id)
  } catch (error) {
    console.error(error)
  }
}

async function toEnd(): Promise<void> {
  await nextTick()
  if (following) list.value?.reveal(shown.value.length - 1)
}

async function poll(mine: number): Promise<void> {
  try {
    const answer = await commands.console(instance.id, next)
    if (mine !== session) return
    // Going back means that another game started.
    if (answer.next < next) rows.value = []
    if (next === 0) skipped.value = answer.skipped
    next = answer.next
    if (answer.lines.length) {
      rows.value = append(rows.value, toRows(answer.lines))
      void toEnd()
    }
    failure.value = ''
  } catch (error) {
    if (mine === session) failure.value = errorText(error)
  }
  if (mine === session && active.value && !failure.value) {
    timer = setTimeout(() => (document.hidden ? wait(mine) : void poll(mine)), PERIOD)
  }
}
/** Nobody is looking: it goes on when the window is visible again. */
function wait(mine: number): void {
  document.addEventListener('visibilitychange', () => mine === session && void poll(mine), { once: true })
}

async function open(): Promise<void> {
  const mine = ++session
  clearTimeout(timer)
  rows.value = []
  skipped.value = false
  failure.value = ''
  next = 0
  following = source.value === LIVE
  if (source.value === LIVE) return poll(mine)
  const file = files.value.find((one) => key(one) === source.value)
  if (!file) {
    source.value = LIVE
    return
  }
  try {
    const lines = await commands.readLog(instance.id, file.kind, file.name)
    if (mine === session) rows.value = toRows(lines)
  } catch (error) {
    if (mine === session) failure.value = errorText(error)
  }
}

watch(source, open)
watch(
  active,
  (now, before) => {
    void listFiles()
    if (now) {
      if (source.value === LIVE) void open()
      else source.value = LIVE
    } else if (before === undefined) void open()
    // The last lines arrive together with the end of the game.
    else if (source.value === LIVE) void poll(++session)
  },
  { immediate: true },
)
watch(
  wanted,
  async (file) => {
    if (!file) return
    wanted.value = undefined
    await listFiles()
    source.value = key(file)
  },
  { immediate: true },
)
onBeforeUnmount(() => {
  session++
  clearTimeout(timer)
})

function filter(level: Level, on: boolean): void {
  const chosen = new Set(levels.value)
  if (on) chosen.add(level)
  else chosen.delete(level)
  levels.value = chosen
}

async function copy(): Promise<void> {
  try {
    await navigator.clipboard.writeText(shown.value.map(({ text }) => text).join('\n'))
    notify('success', t('logs.copied', { count: shown.value.length }))
  } catch (error) {
    report(error)
  }
}
const sharing = ref(false)
const file = computed(() => {
  const found = files.value.find((one) => key(one) === source.value)
  return found ? { kind: found.kind, name: found.name } : null
})
const folder = () => commands.openPlace({ type: 'instance', id: instance.id }).catch(report)
</script>

<template>
  <section class="flex min-h-0 flex-col gap-3" :aria-label="t('logs.title')">
    <div class="flex flex-wrap items-center gap-2">
      <UiSelect v-model="source" :options="sources" :label="t('logs.source')" />
      <label class="field min-w-40 flex-1">
        <Search :size="16" />
        <input v-model="search" type="search" :placeholder="t('logs.search')" :aria-label="t('logs.search')">
      </label>
      <UiButton icon :aria-label="t('logs.copy')" :title="t('logs.copy')" :disabled="!shown.length" @click="copy">
        <Copy />
      </UiButton>
      <UiButton icon :aria-label="t('logs.share')" :title="t('logs.share')" :disabled="!rows.length" @click="sharing = true">
        <Share2 />
      </UiButton>
      <UiButton icon :aria-label="t('instance.folder')" :title="t('instance.folder')" @click="folder">
        <FolderOpen />
      </UiButton>
    </div>
    <FlipGroup class="flex flex-wrap gap-2">
      <UiChip
        v-for="level in LEVELS"
        :key="level"
        :model-value="levels.has(level)"
        @update:model-value="filter(level, $event)"
      >
        {{ t(`logs.level.${level}`) }}
      </UiChip>
    </FlipGroup>
    <p v-if="skipped" class="text-xs text-soft">{{ t('logs.skipped') }}</p>
    <div class="console">
      <p v-if="failure" role="alert" class="p-4 text-(--danger-text)">{{ failure }}</p>
      <StateMessage
        v-else-if="!rows.length"
        fill
        :icon="TextSearch"
        :title="t('logs.empty')"
        :text="t('logs.empty_help')"
      />
      <p v-else-if="!shown.length" class="p-4 text-soft">{{ t('library.nothing') }}</p>
      <VirtualList
        v-else
        ref="list"
        v-slot="{ item }"
        :items="shown"
        :row="ROW"
        class="h-full"
        tabindex="0"
        role="log"
        aria-live="off"
        :aria-label="t('logs.title')"
        @scrolled="following = $event"
      >
        <div class="line" :class="item.level">
          <time>{{ clock(item.time) }}</time>{{ item.text }}
        </div>
      </VirtualList>
    </div>
    <ShareLogDialog v-model:open="sharing" :instance="instance.id" :log="file" />
  </section>
</template>

<style scoped>
.console {
  min-height: 0;
  flex: 1;
  overflow: hidden;
  border-radius: var(--r-card);
  padding: 8px 0;
  background: var(--surface-2);
}
.line {
  height: 19px;
  padding: 0 14px;
  color: var(--text);
  font-family: 'Cascadia Mono', Consolas, 'SF Mono', Menlo, monospace;
  font-size: 12px;
  line-height: 19px;
  user-select: text;
  white-space: pre;
}
.line time {
  display: inline-block;
  min-width: 76px;
  padding-right: 12px;
  color: var(--text-soft);
  user-select: none;
}
.line.warn {
  color: var(--warn-text);
}
.line.error {
  color: var(--danger-text);
}
.line.debug {
  color: var(--text-soft);
}
</style>
