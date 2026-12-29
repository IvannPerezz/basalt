<script setup lang="ts">
import { RotateCcw, Save } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorCode, errorText, report } from '../errors'
import { commands, type InstanceView } from '../ipc/bindings'
import { notify } from '../ui/toasts'
import CollapseBox from '../ui/CollapseBox.vue'
import SkeletonBox from '../ui/SkeletonBox.vue'
import UiButton from '../ui/UiButton.vue'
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
function discard(): void {
  drafts.delete(key)
  void load(undefined)
}
</script>

<template>
  <div class="flex flex-col gap-3" @keydown.ctrl.s.prevent="save()" @keydown.meta.s.prevent="save()">
    <CollapseBox :open="changed">
      <div role="alert" class="flex flex-wrap items-center gap-2 rounded-card bg-surface-3 p-3">
        <p class="min-w-48 flex-1 text-(--warn-text)">{{ t('error.changed') }}</p>
        <UiButton @click="discard">{{ t('files.reload') }}</UiButton>
        <UiButton :loading="saving" @click="save(true)">{{ t('files.overwrite') }}</UiButton>
      </div>
    </CollapseBox>
    <SkeletonBox v-if="!loaded" class="min-h-0 flex-1" />
    <textarea
      v-else
      v-model="text"
      class="editor"
      :readonly="!editable"
      :aria-label="path"
      wrap="off"
      spellcheck="false"
      autocomplete="off"
      autocapitalize="off"
    />
    <div class="flex min-h-9 items-center gap-2">
      <p class="min-w-0 flex-1 text-xs" :class="problem ? 'text-(--danger-text)' : 'text-soft'" role="status">
        <template v-if="problem">{{ problem }}</template>
        <template v-else-if="!editable">{{ t('files.read_only') }}</template>
        <template v-else-if="playing">{{ t('files.playing') }}</template>
      </p>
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
.editor {
  min-height: 0;
  flex: 1;
  border-radius: var(--r-card);
  padding: 12px 14px;
  background: var(--surface-2);
  color: var(--text-strong);
  font-family: 'Cascadia Mono', Consolas, 'SF Mono', Menlo, monospace;
  font-size: 13px;
  line-height: 20px;
  outline: none;
  resize: none;
  tab-size: 4;
  user-select: text;
}
.editor:focus-visible {
  box-shadow: inset 0 0 0 2px var(--accent-text);
}
</style>
