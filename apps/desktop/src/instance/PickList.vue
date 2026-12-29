<script setup lang="ts">
import { Check, Search } from '@lucide/vue'
import { computed, nextTick, ref, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import SkeletonBox from '../ui/SkeletonBox.vue'
import VirtualList from '../ui/VirtualList.vue'

export interface Choice {
  value: string
  tags?: readonly { text: string; good?: boolean }[]
  /** Why it cannot be chosen. */
  disabled?: string
}

/** Long list to choose one version, with a search. */
const { choices, loading = false } = defineProps<{
  choices: readonly Choice[]
  /** Only read aloud: the button that opens the list already shows it. */
  label: string
  loading?: boolean
  /** Text when there is nothing to choose. */
  empty: string
}>()
const emit = defineEmits<{ picked: [] }>()
const model = defineModel<string>({ required: true })
const { t } = useI18n()

const ROW = 36
const id = useId()
const search = ref('')
const list = useTemplateRef('list')
const shown = computed(() => {
  const text = search.value.trim().toLowerCase()
  return text ? choices.filter(({ value }) => value.toLowerCase().includes(text)) : choices
})
const index = computed(() => shown.value.findIndex(({ value }) => value === model.value))

// Shows the choice when the list changes, not when the user clicks on it.
watch(
  () => [choices, loading] as const,
  async () => {
    await nextTick()
    if (index.value >= 0) list.value?.reveal(index.value, true)
  },
  { immediate: true },
)

function pick({ value, disabled }: Choice): void {
  if (disabled) return
  model.value = value
  emit('picked')
}

function move(event: KeyboardEvent): void {
  if (event.key === 'Enter') {
    event.preventDefault()
    // A search with one answer chooses it.
    const choice = shown.value[index.value] ?? shown.value[0]
    if (choice) pick(choice)
    return
  }
  const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 6, PageUp: -6 }[event.key]
  if (!step) return
  event.preventDefault()
  const last = shown.value.length - 1
  const direction = Math.sign(step)
  let next = Math.min(Math.max(index.value + step, 0), last)
  while (shown.value[next]?.disabled && next + direction >= 0 && next + direction <= last) next += direction
  const choice = shown.value[next]
  if (!choice || choice.disabled) return
  model.value = choice.value
  list.value?.reveal(next)
}
</script>

<template>
  <div class="grid min-w-0 content-start gap-2" @keydown="move">
    <label class="field">
      <Search :size="16" />
      <input
        v-model="search"
        autofocus
        type="search"
        role="combobox"
        aria-expanded="true"
        :aria-controls="`${id}-list`"
        :aria-activedescendant="index >= 0 ? `${id}-${index}` : undefined"
        :aria-label="t('create.search', { what: label })"
        :placeholder="t('state.search')"
      >
    </label>
    <div class="box" :aria-busy="loading">
      <div v-if="loading" class="grid gap-2 p-2">
        <SkeletonBox v-for="i in 5" :key="i" class="h-7" />
      </div>
      <p v-else-if="!shown.length" class="p-4 text-center text-soft">
        {{ choices.length ? t('library.nothing') : empty }}
      </p>
      <VirtualList
        v-else
        :id="`${id}-list`"
        ref="list"
        v-slot="{ item, index: i }"
        :items="shown"
        :row="ROW"
        class="h-full"
        role="listbox"
        :aria-label="label"
      >
        <div
          :id="`${id}-${i}`"
          role="option"
          class="row"
          :class="{ on: item.value === model, off: item.disabled }"
          :aria-selected="item.value === model"
          :aria-disabled="Boolean(item.disabled)"
          :title="item.disabled"
          @click="pick(item)"
        >
          <span class="truncate tabular-nums">{{ item.value }}</span>
          <span v-for="tag in item.tags" :key="tag.text" class="tag" :class="{ good: tag.good }">{{ tag.text }}</span>
          <Check v-if="item.value === model" :size="16" class="ml-auto flex-none" />
        </div>
      </VirtualList>
    </div>
  </div>
</template>

<style scoped>
.box {
  height: 216px;
  overflow: hidden;
  border-radius: var(--r-area);
  background: var(--plain);
}
.box :deep([role='listbox'] > div),
.box :deep([role='listbox'] > div > div) {
  min-width: 0;
}
.row {
  display: flex;
  height: 36px;
  align-items: center;
  gap: 6px;
  padding: 0 12px;
  color: var(--text-strong);
}
.row:hover:not(.off) {
  background: var(--plain);
}
.row.on {
  background: var(--plain-hover);
  color: var(--accent-text);
  font-weight: 700;
}
.row.off {
  color: var(--text-soft);
  text-decoration: line-through;
}
.tag {
  flex: none;
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain-hover);
  color: var(--text);
  font-size: 11px;
  font-weight: 600;
}
.tag.good {
  color: var(--good-text);
}
</style>
