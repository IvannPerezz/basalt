<script setup lang="ts">
import { CircleCheck, Search } from '@lucide/vue'
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorText, report } from '../errors'
import { commands, type JavaInstall } from '../ipc/bindings'
import UiButton from '../ui/UiButton.vue'
import UiMenu from '../ui/UiMenu.vue'

/** Java executable, or nothing to use the one of the launcher. It is run to know that it works. */
const { major } = defineProps<{ label: string; major?: number }>()
const model = defineModel<string | null>({ required: true })
const { t } = useI18n()

const text = ref(model.value ?? '')
const found = ref<JavaInstall>()
const failure = ref('')
const checking = ref(false)
const installs = ref<JavaInstall[]>()
const searching = ref(false)

watch(model, (path) => (text.value = path ?? ''))

async function choose(path: string): Promise<void> {
  text.value = path.trim()
  found.value = undefined
  failure.value = ''
  if (!text.value) {
    model.value = null
    return
  }
  checking.value = true
  try {
    const java = await commands.checkJava(text.value)
    if (major && java.major !== major) {
      failure.value = t('java.other_version', { found: java.major, wanted: major })
      return
    }
    found.value = java
    model.value = java.path
  } catch (error) {
    failure.value = errorText(error)
  } finally {
    checking.value = false
  }
}

async function detect(toggle: () => void): Promise<void> {
  if (!installs.value) {
    searching.value = true
    try {
      const all = await commands.detectJava()
      installs.value = major ? all.filter((java) => java.major === major) : all
    } catch (error) {
      report(error)
    } finally {
      searching.value = false
    }
  }
  toggle()
}
</script>

<template>
  <div class="grid gap-1">
    <div class="flex gap-2">
      <label class="field min-w-0 flex-1" :class="{ invalid: failure }">
        <input
          :value="text"
          spellcheck="false"
          :placeholder="t('java.automatic')"
          :aria-label="label"
          @change="choose(($event.target as HTMLInputElement).value)"
        >
        <CircleCheck v-if="found" :size="16" class="text-(--good-text)" />
      </label>
      <UiMenu
        v-slot="{ toggle, attrs }"
        :label="t('java.detected')"
        :items="
          installs?.length
            ? installs.map((java) => ({
              label: `Java ${java.version} · ${java.path}`,
              action: () => void choose(java.path),
            }))
            : [{ label: t('java.none'), disabled: true, action: () => undefined }]
        "
      >
        <UiButton v-bind="attrs" :loading="searching || checking" @click="detect(toggle)">
          <Search v-if="!searching && !checking" /> {{ t('java.detect') }}
        </UiButton>
      </UiMenu>
    </div>
    <p v-if="failure" role="alert" class="text-(--danger-text)">{{ failure }}</p>
    <p v-else-if="found" class="text-soft">Java {{ found.version }} ({{ found.arch }})</p>
  </div>
</template>
