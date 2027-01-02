<script setup lang="ts">
import { vPress } from '../motion'

/** Ways an icon could look, each one seen as the finished icon. */
defineProps<{
  /** With `ink`, the picture is only a shape that is filled with that color. */
  choices: readonly { id: string; background: string | undefined; ink?: string }[]
  picture: string
  chosen: string
}>()
const emit = defineEmits<{ choose: [index: number] }>()
</script>

<template>
  <div class="grid grid-cols-6 gap-3">
    <button
      v-for="(one, index) in choices"
      :key="one.id"
      v-press
      type="button"
      class="choice"
      :class="{ on: one.id === chosen }"
      :style="{ background: one.background }"
      :aria-label="one.id"
      :aria-pressed="one.id === chosen"
      @click="emit('choose', index)"
    >
      <span v-if="one.ink" :style="{ background: one.ink, maskImage: `url(${picture})` }" />
      <img v-else-if="picture" :src="picture" alt="" draggable="false">
    </button>
  </div>
</template>

<style scoped>
.choice {
  overflow: hidden;
  aspect-ratio: 1;
  border-radius: 24%;
  box-shadow: inset 0 0 0 1px var(--plain-line);
}
.choice.on {
  outline: 2px solid var(--text-strong);
  outline-offset: 2px;
}
.choice img,
.choice span {
  display: block;
  width: 100%;
  height: 100%;
}
.choice span {
  mask-size: 100% 100%;
}
</style>
