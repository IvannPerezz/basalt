<script setup lang="ts" generic="T">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue'

/** Long list whose rows have the same height. Only the visible ones exist. */
const { items, row } = defineProps<{ items: readonly T[]; row: number }>()
defineSlots<{ default: (props: { item: T; index: number }) => unknown }>()
const emit = defineEmits<{ scrolled: [atEnd: boolean] }>()

const EXTRA = 8
const box = useTemplateRef('box')
const top = ref(0)
const height = ref(0)

const first = computed(() => Math.max(0, Math.floor(top.value / row) - EXTRA))
const visible = computed(() =>
  items.slice(first.value, Math.ceil((top.value + height.value) / row) + EXTRA),
)

function scroll(): void {
  if (!box.value) return
  top.value = box.value.scrollTop
  emit('scrolled', box.value.scrollHeight - top.value - box.value.clientHeight < row * 2)
}

const sizes = new ResizeObserver(() => (height.value = box.value?.clientHeight ?? 0))
onMounted(() => {
  if (!box.value) return
  height.value = box.value.clientHeight
  sizes.observe(box.value)
})
onBeforeUnmount(() => sizes.disconnect())

/** Moves only what is needed to see the row, unless `center`. */
function reveal(index: number, center = false): void {
  if (!box.value) return
  const [start, room] = [index * row, box.value.clientHeight]
  const from = box.value.scrollTop
  if (center) box.value.scrollTop = start - room / 2
  else if (start < from) box.value.scrollTop = start
  else if (start + row > from + room) box.value.scrollTop = start + row - room
}
defineExpose({ reveal })
</script>

<template>
  <div ref="box" class="relative overflow-auto" @scroll.passive="scroll">
    <div class="min-w-max" :style="{ height: `${items.length * row}px` }">
      <div class="min-w-max" :style="{ transform: `translateY(${first * row}px)` }">
        <template v-for="(item, i) in visible" :key="first + i">
          <slot :item :index="first + i" />
        </template>
      </div>
    </div>
  </div>
</template>
