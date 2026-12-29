<script setup lang="ts">
import { Download } from '@lucide/vue'
import { useTemplateRef } from 'vue'

import { motionLevel, motionOf } from '../motion'

/** Downloads in the title bar. The icon of what is being installed flies to it. */
defineProps<{ count: number; label: string }>()
const target = useTemplateRef('target')

async function receive(source: HTMLElement): Promise<void> {
  const end = target.value
  if (!end) return
  if (motionLevel() === 'full') {
    const [a, b] = [source.getBoundingClientRect(), end.getBoundingClientRect()]
    const copy = source.cloneNode(true) as HTMLElement
    Object.assign(copy.style, {
      position: 'fixed',
      left: `${a.left}px`,
      top: `${a.top}px`,
      width: `${a.width}px`,
      height: `${a.height}px`,
      margin: '0',
      zIndex: '70',
      pointerEvents: 'none',
    })
    copy.setAttribute('aria-hidden', 'true')
    document.body.append(copy)
    const flight = motionOf(copy)
    const x = b.left + b.width / 2 - a.left - a.width / 2
    const y = b.top + b.height / 2 - a.top - a.height / 2
    // Each axis at its own pace draws an arc.
    void flight.to({ y }, 'exit')
    void flight.to({ x, scale: 16 / a.width }, 'ui')
    await flight.to({ opacity: 0.4 }, 'ui')
    copy.remove()
  }
  motionOf(end).set({ scale: 1.25 })
  void motionOf(end).to({ scale: 1 }, 'bouncy')
}
defineExpose({ receive })
</script>

<template>
  <div ref="target" class="flex h-7 items-center gap-1.5 rounded-(--r-pill) bg-(--plain) px-2.5" :aria-label="label" role="status">
    <Download :size="15" />
    <span class="text-xs font-semibold text-strong tabular-nums">{{ count }}</span>
  </div>
</template>
