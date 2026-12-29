<script setup lang="ts">
import { ImagePlus, Trash2 } from '@lucide/vue'
import { useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { notify } from '../ui/toasts'
import { iconFromFile } from './icon'
import InstanceIcon from './InstanceIcon.vue'

defineProps<{ name: string }>()
const model = defineModel<string | null>({ required: true })
const { t } = useI18n()
const input = useTemplateRef('input')

/** The first click takes the picture away and the next one looks for another. */
function press(): void {
  if (model.value) model.value = null
  else input.value?.click()
}

async function read(): Promise<void> {
  const file = input.value?.files?.[0]
  if (input.value) input.value.value = ''
  if (!file) return
  try {
    model.value = await iconFromFile(file)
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
