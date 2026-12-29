<script setup lang="ts">
import { ArrowDown, ArrowUp, RotateCcw, Save, Search, X } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorCode, errorText, report } from '../errors'
import { commands, type InstanceView } from '../ipc/bindings'
import { notify } from '../ui/toasts'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import UiButton from '../ui/UiButton.vue'
import { findAll, kindOf, paint, placeOf } from './editor'
import { draftKey, drafts, giveShape, takeShape } from './files'

/** Edits a text of an instance. What was not saved waits until the user comes back. */
const { instance, path } = defineProps<{ instance: InstanceView; path: string }>()
const emit = defineEmits<{ refused: [error: unknown]; saved: [] }>()
const { t } = useI18n()

const key = draftKey(instance.id, path)
const loaded = ref(false)
const editable = ref(true)
/** Exactly what the file said. */
const before = ref('')
const text = ref('')
const saving = ref(false)
const problem = ref('')
/** Someone else changed the file. */
const changed = ref(false)

const shape = computed(() => takeShape(before.value))
const dirty = computed(() => loaded.value && editable.value && text.value !== shape.value.text)
const playing = computed(() => instance.activity?.type === 'running')

async function load(draft = drafts.get(key)): Promise<void> {
  try {
    const file = await commands.readFile(instance.id, path)
    editable.value = file.editable
    // The draft remembers what the file said then, so saving it finds later changes.
    before.value = draft?.before ?? file.text
    text.value = draft?.text ?? shape.value.text
    changed.value = before.value !== file.text
    problem.value = ''
    loaded.value = true
  } catch (error) {
    if (loaded.value) report(error)
    else emit('refused', error)
  }
}
onMounted(() => load())

function keep(): void {
  if (dirty.value) drafts.set(key, { before: before.value, text: text.value })
  else if (loaded.value) drafts.delete(key)
}
onBeforeUnmount(keep)

async function save(force = false): Promise<void> {
  if (saving.value || !(dirty.value || force)) return
  saving.value = true
  problem.value = ''
  const raw = giveShape(text.value, shape.value)
  try {
    await commands.saveFile(instance.id, path, force ? null : before.value, raw)
    before.value = raw
    changed.value = false
    drafts.delete(key)
    notify('success', t('files.saved'))
    emit('saved')
  } catch (error) {
    if (errorCode(error) === 'changed') changed.value = true
    else problem.value = errorText(error)
  } finally {
    saving.value = false
  }
}
/** The colors are drawn behind the text, which is transparent. Only the lines in view exist. */
const LINE = 20
const EDGE = { x: 14, y: 12 }
const kind = kindOf(path)
const area = useTemplateRef('area')
const view = ref({ top: 0, left: 0, width: 0, height: 0 })
const lines = computed(() => text.value.split('\n'))
const first = computed(() => Math.max(0, Math.floor((view.value.top - EDGE.y) / LINE)))
const visible = computed(() =>
  lines.value
    .slice(first.value, first.value + Math.ceil(view.value.height / LINE) + 1)
    .map((line) => paint(line, kind)),
)
function look(): void {
  const box = area.value
  if (box) view.value = { top: box.scrollTop, left: box.scrollLeft, width: box.clientWidth, height: box.clientHeight }
}
const sizes = new ResizeObserver(look)
watch(area, (box) => {
  sizes.disconnect()
  if (box) sizes.observe(box)
})
// A shorter text can move without an event.
watch(text, () => void nextTick(look))
onBeforeUnmount(() => sizes.disconnect())

const finding = ref(false)
const search = ref('')
const at = ref(0)
const field = useTemplateRef('field')
const found = computed(() => (finding.value ? findAll(text.value, search.value) : []))
const mark = computed(() => {
  const index = found.value[at.value]
  if (index === undefined) return undefined
  const { line, column } = placeOf(text.value, index)
  return {
    line,
    before: lines.value[line]?.slice(0, column) ?? '',
    text: text.value.slice(index, index + search.value.length),
  }
})
const pointer = useTemplateRef('pointer')
async function showMark(): Promise<void> {
  await nextTick()
  const [box, spot] = [area.value, pointer.value]
  if (!box || !spot || !mark.value) return
  const top = mark.value.line * LINE + EDGE.y
  if (top < box.scrollTop + LINE || top > box.scrollTop + box.clientHeight - LINE * 2) box.scrollTop = top - box.clientHeight / 2
  const left = spot.offsetLeft + EDGE.x
  if (left < box.scrollLeft || left + spot.offsetWidth > box.scrollLeft + box.clientWidth) box.scrollLeft = left - box.clientWidth / 2
  look()
}
watch(search, () => {
  at.value = 0
  void showMark()
})
watch(found, ({ length }) => {
  if (at.value >= length) at.value = Math.max(0, length - 1)
})
function step(by: number): void {
  const { length } = found.value
  if (!length) return
  at.value = (at.value + by + length) % length
  void showMark()
}
async function find(): Promise<void> {
  const box = area.value
  if (!box) return
  const chosen = box.value.slice(box.selectionStart, box.selectionEnd)
  if (document.activeElement === box && chosen && !chosen.includes('\n')) search.value = chosen
  finding.value = true
  await nextTick()
  field.value?.focus()
  field.value?.select()
  void showMark()
}
// Before the first click in the text, nothing here has the focus.
function keys(event: KeyboardEvent): void {
  if (event.key.toLowerCase() !== 'f' || !(event.ctrlKey || event.metaKey) || event.altKey) return
  event.preventDefault()
  void find()
}
onMounted(() => addEventListener('keydown', keys))
onBeforeUnmount(() => removeEventListener('keydown', keys))

/** The place that was found stays chosen in the text. */
function stopFinding(): void {
  const index = found.value[at.value]
  finding.value = false
  const box = area.value
  if (!box) return
  box.focus({ preventScroll: true })
  if (index !== undefined) box.setSelectionRange(index, index + search.value.length)
}

function discard(): void {
  drafts.delete(key)
  void load(undefined)
}
</script>

<template>
  <div
    class="flex flex-col gap-3"
    @keydown.ctrl.s.prevent="save()"
    @keydown.meta.s.prevent="save()"
  >
    <CollapseBox :open="changed">
      <div role="alert" class="flex flex-wrap items-center gap-2 rounded-card bg-surface-3 p-3">
        <p class="min-w-48 flex-1 text-(--warn-text)">{{ t('error.changed') }}</p>
        <UiButton @click="discard">{{ t('files.reload') }}</UiButton>
        <UiButton :loading="saving" @click="save(true)">{{ t('files.overwrite') }}</UiButton>
      </div>
    </CollapseBox>
    <CollapseBox :open="finding">
      <div class="flex items-center gap-2">
        <label class="field min-w-0 flex-1">
          <Search :size="16" />
          <input
            ref="field"
            v-model="search"
            type="search"
            spellcheck="false"
            :placeholder="t('files.find')"
            :aria-label="t('files.find')"
            @keydown.enter.exact.prevent="step(1)"
            @keydown.shift.enter.prevent="step(-1)"
            @keydown.esc.stop.prevent="stopFinding"
          >
        </label>
        <span v-if="search" class="px-1 text-xs text-soft tabular-nums" role="status">
          {{ found.length ? t('files.found', { at: at + 1, count: found.length }) : t('library.nothing') }}
        </span>
        <UiButton icon :disabled="!found.length" :aria-label="t('files.previous')" :title="t('files.previous')" @click="step(-1)"><ArrowUp /></UiButton>
        <UiButton icon :disabled="!found.length" :aria-label="t('files.next')" :title="t('files.next')" @click="step(1)"><ArrowDown /></UiButton>
        <UiButton icon variant="quiet" :aria-label="t('window.close')" @click="stopFinding"><X /></UiButton>
      </div>
    </CollapseBox>
    <SkeletonBox v-if="!loaded" class="min-h-0 flex-1" />
    <div v-else class="paper">
      <div class="colors" aria-hidden="true" :style="{ width: `${view.width}px`, height: `${view.height}px` }">
        <div :style="{ transform: `translate(${EDGE.x - view.left}px, ${EDGE.y + first * LINE - view.top}px)` }">
          <div v-for="(pieces, i) in visible" :key="i" class="line"><span v-for="(piece, j) in pieces" :key="j" :class="piece.shade">{{ piece.text }}</span></div>
        </div>
        <div v-if="mark" class="found" :style="{ transform: `translate(${EDGE.x - view.left}px, ${EDGE.y + mark.line * LINE - view.top}px)` }">{{ mark.before }}<mark ref="pointer">{{ mark.text }}</mark></div>
      </div>
      <textarea
        ref="area"
        v-model="text"
        class="editor"
        :readonly="!editable"
        :aria-label="path"
        wrap="off"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        @scroll.passive="look"
      />
    </div>
    <div class="flex min-h-9 items-center gap-2">
      <p class="min-w-0 flex-1 text-xs" :class="problem ? 'text-(--danger-text)' : 'text-soft'" role="status">
        <template v-if="problem">{{ problem }}</template>
        <template v-else-if="!editable">{{ t('files.read_only') }}</template>
        <template v-else-if="playing">{{ t('files.playing') }}</template>
      </p>
      <UiButton icon variant="quiet" :disabled="!loaded" :aria-label="t('files.find')" :title="t('files.find')" @click="find"><Search /></UiButton>
      <template v-if="editable">
        <UiButton variant="quiet" :disabled="!dirty" @click="discard"><RotateCcw /> {{ t('files.discard') }}</UiButton>
        <UiButton variant="primary" :disabled="!dirty || changed" :loading="saving" @click="save()">
          <Save /> {{ t('state.save') }}
        </UiButton>
      </template>
    </div>
  </div>
</template>

<style scoped>
.paper {
  position: relative;
  min-height: 0;
  flex: 1;
  border-radius: var(--r-card);
  background: var(--surface-2);
}
.colors {
  position: absolute;
  overflow: hidden;
  border-radius: inherit;
  color: var(--text-strong);
}
.found {
  position: absolute;
  top: 0;
  left: 0;
  color: transparent;
}
.found mark {
  border-radius: 3px;
  background: color-mix(in srgb, var(--accent) 45%, transparent);
  color: transparent;
}
.line {
  height: 20px;
}
.note {
  color: var(--text-soft);
  font-style: normal;
}
.key {
  color: var(--accent-text);
}
.text {
  color: var(--good-text);
}
.value {
  color: var(--warn-text);
}
.colors,
.editor {
  font-family: 'Cascadia Mono', Consolas, 'SF Mono', Menlo, monospace;
  font-size: 13px;
  line-height: 20px;
  letter-spacing: 0;
  tab-size: 4;
  white-space: pre;
}
.editor {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: inherit;
  padding: 12px 14px;
  background: transparent;
  caret-color: var(--text-strong);
  color: transparent;
  outline: none;
  resize: none;
  user-select: text;
}
.editor::selection {
  background: color-mix(in srgb, var(--accent) 35%, transparent);
  color: transparent;
}
.editor:focus-visible {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
</style>
