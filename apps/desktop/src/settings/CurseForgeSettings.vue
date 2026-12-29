<script setup lang="ts">
import { CircleCheck, ExternalLink, Trash2 } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type CurseForgeKey } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'

const APPLY = 'https://forms.monday.com/forms/dce5ccb7afda9a1c21dab1a1aa1d84eb?r=use1'

const { t } = useI18n()
const state = ref<CurseForgeKey>()
/** What is being written. The saved key never comes back to the window. */
const key = ref('')
const failure = ref('')
const working = ref(false)

const apply = () => commands.openPlace({ type: 'page', url: APPLY }).catch(report)

async function change(value: string | null): Promise<void> {
  working.value = true
  failure.value = ''
  try {
    state.value = await commands.setCurseforgeKey(value)
    key.value = ''
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    working.value = false
  }
}

onMounted(async () => {
  try {
    state.value = await commands.curseforgeKey()
  } catch (error) {
    report(error)
  }
})
</script>

<template>
  <div class="grid gap-4">
    <p>{{ t('curseforge.explain') }}</p>
    <div v-if="state && state !== 'missing'" class="flex items-center gap-3 rounded-card bg-surface-3 p-3 pl-4">
      <CircleCheck :size="18" class="flex-none text-(--good-text)" />
      <p class="flex-1 font-semibold text-strong">{{ t(`curseforge.${state}`) }}</p>
      <UiButton v-if="state === 'saved'" variant="quiet" :disabled="working" @click="change(null)">
        <Trash2 /> {{ t('curseforge.remove') }}
      </UiButton>
    </div>
    <form class="grid gap-1.5" @submit.prevent="change(key.trim())">
      <label class="font-semibold text-strong" for="curseforge-key">
        {{ t(state === 'saved' ? 'curseforge.other_key' : 'curseforge.key') }}
      </label>
      <div class="flex gap-2">
        <span class="field min-w-0 flex-1" :class="{ invalid: failure }">
          <input
            id="curseforge-key"
            v-model="key"
            type="password"
            autocomplete="off"
            spellcheck="false"
            :aria-describedby="failure ? 'curseforge-failure' : undefined"
          >
        </span>
        <UiButton type="submit" variant="primary" :loading="working" :disabled="!key.trim()">
          {{ t('curseforge.save') }}
        </UiButton>
      </div>
      <p v-if="failure" id="curseforge-failure" role="alert" class="text-(--danger-text)">{{ failure }}</p>
    </form>
    <UiButton class="justify-self-start" @click="apply"><ExternalLink /> {{ t('curseforge.apply') }}</UiButton>
  </div>
</template>
