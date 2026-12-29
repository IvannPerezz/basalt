<script setup lang="ts">
import { ImagePlus, Trash2 } from '@lucide/vue'
import { useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { notify } from '../ui/toasts'
import InstanceIcon from './InstanceIcon.vue'

defineProps<{ name: string }>()
const model = defineModel<string | null>({ required: true })
const { t } = useI18n()
const input = useTemplateRef('input')

const SIDE = 128

/** The first click takes the picture away and the next one looks for another. */
function press(): void {
  if (model.value) model.value = null
  else input.value?.click()
}

/** The picture is drawn again as a small square PNG, so nothing else in the file is kept. */
async function read(): Promise<void> {
  const file = input.value?.files?.[0]
  if (input.value) input.value.value = ''
  if (!file) return
  try {
    const picture = await createImageBitmap(file)
    const side = Math.min(picture.width, picture.height)
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = SIDE
    const context = canvas.getContext('2d')
    if (!context) return
    // Pixel art must not become blurry.
    context.imageSmoothingEnabled = side > SIDE
    context.imageSmoothingQuality = 'high'
    const [x, y] = [(picture.width - side) / 2, (picture.height - side) / 2]
    context.drawImage(picture, x, y, side, side, 0, 0, SIDE, SIDE)
    model.value = canvas.toDataURL('image/png')
  } catch {
    notify('error', t('instance.bad_icon'))
  }
}
</script>

<template>
  <div class="relative flex-none">
    <button
      type="button"
      class="pick"
      :aria-label="model ? t('instance.remove_icon') : t('instance.choose_icon')"
      :title="model ? t('instance.remove_icon') : t('instance.choose_icon')"
      @click="press"
    >
      <InstanceIcon :instance="{ name: name || '?', icon: model }" :size="76" />
      <span class="over"><component :is="model ? Trash2 : ImagePlus" :size="22" /></span>
    </button>
    <input ref="input" type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden @change="read">
  </div>
</template>

<style scoped>
.pick {
  position: relative;
  display: block;
  border-radius: 18px;
}
.over {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  border-radius: inherit;
  background: rgba(0, 0, 0, 0.5);
  color: #fff;
  opacity: 0;
  transition: opacity 0.15s;
}
.pick:hover .over,
.pick:focus-visible .over {
  opacity: 1;
}
</style>
