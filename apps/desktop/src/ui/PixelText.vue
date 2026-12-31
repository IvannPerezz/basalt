<script setup lang="ts">
import { computed } from 'vue'

import { pixelText } from './pixelLetters'

/** The name of a player like in the chat of the game, with its shadow. */
const { text } = defineProps<{ text: string }>()
const drawn = computed(() => pixelText(text))
</script>

<template>
  <svg
    v-if="drawn"
    class="pixels"
    role="img"
    :aria-label="text"
    :viewBox="`0 0 ${drawn.width + 1} 9`"
    :style="{ '--wide': drawn.width + 1 }"
  >
    <path :d="drawn.path" transform="translate(1 1)" opacity="0.25" />
    <path :d="drawn.path" />
  </svg>
  <template v-else>{{ text }}</template>
</template>

<style scoped>
.pixels {
  /* Whole pixels of the screen, so all are of the same size. */
  --pixel: max(1px, round(0.11em, 1px));

  display: inline-block;
  margin-inline-start: 0.08em;
  width: calc(var(--wide) * var(--pixel));
  height: calc(9 * var(--pixel));
  fill: currentcolor;
  shape-rendering: crispedges;
  /* The last two rows are under the line. */
  vertical-align: calc(-2 * var(--pixel));
}
</style>
