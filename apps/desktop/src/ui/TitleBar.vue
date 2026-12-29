<script setup lang="ts">
import { appearance } from '../appearance'
import { isMac, useAppWindow } from '../window'
import WindowControls from './WindowControls.vue'

const { focused, maximized, fullscreen, minimize, toggleMaximize, close } = useAppWindow()
</script>

<template>
  <header v-if="!fullscreen" class="bar" :class="{ mac: isMac }" data-tauri-drag-region>
    <slot />
    <div class="flex-1 self-stretch" data-tauri-drag-region />
    <slot name="end" />
    <WindowControls
      v-if="!isMac"
      :look="appearance.windowButtons"
      :focused
      :maximized
      @minimize="minimize"
      @toggle-maximize="toggleMaximize"
      @close="close"
    />
  </header>
</template>

<style scoped>
.bar {
  position: fixed;
  inset: 0 0 auto;
  z-index: 30;
  display: flex;
  height: 44px;
  align-items: center;
  gap: 10px;
  padding-left: 16px;
}
.bar.mac {
  padding-left: 84px;
}
/* The content fades under the bar instead of meeting a line. */
.bar::before {
  content: '';
  position: absolute;
  inset: 0 0 -14px;
  z-index: -1;
  background: linear-gradient(var(--surface-1) 45%, transparent);
  backdrop-filter: blur(14px);
  mask-image: linear-gradient(#000 70%, transparent);
  pointer-events: none;
}
:global([data-performance='true'] header.bar[data-tauri-drag-region]::before) {
  backdrop-filter: none;
}
/* A solid bar with a clear end. */
:global([data-design='basalt'] header.bar[data-tauri-drag-region]::before) {
  inset: 0;
  background: var(--surface-2);
  box-shadow: inset 0 -1px 0 var(--plain-line);
  backdrop-filter: none;
  mask-image: none;
}
</style>
