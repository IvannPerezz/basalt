<script setup lang="ts">
import { Copy, ExternalLink, LoaderCircle } from '@lucide/vue'
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'

import { errorCode, errorText, report } from '../errors'
import { commands, type DeviceCode } from '../ipc/bindings'
import { useAccounts } from '../stores/accounts'
import { notify } from '../ui/toasts'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'

const { t } = useI18n()
const accounts = useAccounts()
const route = useRoute()

const waiting = ref(false)
const device = ref<DeviceCode>()
const failure = ref('')
/** Answers of an attempt that was replaced are ignored. */
let attempt = 0

async function run(sign: (mine: () => boolean) => Promise<{ name: string }>): Promise<void> {
  const number = ++attempt
  const mine = () => number === attempt
  waiting.value = true
  device.value = undefined
  failure.value = ''
  try {
    const { name } = await sign(mine)
    if (!mine()) return
    // The home page already greets.
    if (route.name !== 'home') notify('success', t('account.welcome', { name }))
    await accounts.signedIn()
  } catch (error) {
    if (mine() && errorCode(error) !== 'cancelled') failure.value = errorText(error)
  } finally {
    if (mine()) waiting.value = false
  }
}

const withBrowser = () => run(() => commands.signIn())
const withCode = () =>
  run(async (mine) => {
    const code = await commands.startDeviceSignIn()
    if (mine()) device.value = code
    return commands.finishDeviceSignIn()
  })

async function copy(): Promise<void> {
  if (!device.value) return
  await navigator.clipboard.writeText(device.value.code)
  notify('success', t('state.copied'))
}
const openPage = () => commands.openPlace({ type: 'device_sign_in' }).catch(report)

watch(
  () => accounts.signingIn,
  (open) => {
    if (open) {
      failure.value = ''
      device.value = undefined
      if (accounts.byCode) void withCode()
    } else {
      attempt++
      if (waiting.value) void commands.cancelSignIn().catch(report)
      waiting.value = false
    }
  },
)
</script>

<template>
  <UiModal v-model:open="accounts.signingIn" :title="t('account.sign_in')">
    <div v-if="device" class="grid justify-items-center gap-3 text-center">
      <p>{{ t('account.code_help', { address: device.address }) }}</p>
      <p class="text-3xl font-bold tracking-widest text-strong select-text">{{ device.code }}</p>
      <div class="flex gap-2">
        <UiButton @click="copy"><Copy /> {{ t('state.copy') }}</UiButton>
        <UiButton variant="primary" @click="openPage">
          <ExternalLink /> {{ t('account.open_page') }}
        </UiButton>
      </div>
    </div>
    <p v-else-if="!waiting">{{ t('account.explain') }}</p>
    <p v-if="waiting" class="mt-3 flex items-center justify-center gap-2" role="status">
      <LoaderCircle :size="18" class="animate-spin" /> {{ t('account.waiting') }}
    </p>
    <p v-if="failure" role="alert" class="mt-3 text-(--danger-text)">{{ failure }}</p>
    <template #actions>
      <UiButton v-if="!device" variant="quiet" @click="withCode">{{ t('account.use_code') }}</UiButton>
      <UiButton v-if="waiting" @click="accounts.signingIn = false">{{ t('state.cancel') }}</UiButton>
      <UiButton v-else variant="primary" @click="withBrowser">
        {{ failure ? t('state.retry') : t('account.with_browser') }}
      </UiButton>
    </template>
  </UiModal>
</template>
