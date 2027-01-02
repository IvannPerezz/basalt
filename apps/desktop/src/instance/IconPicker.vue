<script setup lang="ts">
import { Pencil } from '@lucide/vue'
import { ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import IconDialog from './IconDialog.vue'
import InstanceIcon from './InstanceIcon.vue'

defineProps<{ name: string }>()
const model = defineModel<string | null>({ required: true })
const { t } = useI18n()
const open = ref(false)
const button = useTemplateRef('button')
</script>

<template>
  <div class="relative flex-none">
    <button
      ref="button"
      type="button"
      class="pick"
      :aria-label="t('instance.choose_icon')"
      :title="t('instance.choose_icon')"
      @click="open = true"
    >
      <InstanceIcon :instance="{ name: name || '?', icon: model }" :size="76" />
      <span class="over"><Pencil :size="22" /></span>
    </button>
    <IconDialog v-model:open="open" v-model:icon="model" :name="name || '?'" :origin="button" />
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
