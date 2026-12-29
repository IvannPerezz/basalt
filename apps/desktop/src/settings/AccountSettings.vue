<script setup lang="ts">
import { LogOut, Plus, RefreshCw, UserRound } from '@lucide/vue'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'

import AccountFace from '../accounts/AccountFace.vue'
import { report } from '../errors'
import { useFormat } from '../format'
import { commands } from '../ipc/bindings'
import { useAccounts } from '../stores/accounts'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'

const { t } = useI18n()
const { ago } = useFormat()
const accounts = useAccounts()
const refreshing = ref('')

async function refresh(id: string): Promise<void> {
  refreshing.value = id
  try {
    await commands.refreshAccount(id)
    await accounts.load()
  } catch (error) {
    report(error)
  } finally {
    refreshing.value = ''
  }
}
</script>

<template>
  <div class="grid justify-items-start gap-4">
    <p>{{ t('account.explain') }}</p>
    <StateMessage
      v-if="!accounts.list.length"
      :icon="UserRound"
      :title="t('account.none')"
      :text="t('account.needed')"
      class="w-full"
    />
    <ul v-else class="grid w-full gap-2">
      <li v-for="account in accounts.list" :key="account.id" class="flex items-center gap-3 rounded-card bg-surface-3 p-3">
        <AccountFace :id="account.id" :size="40" />
        <div class="min-w-0 flex-1">
          <h2 class="truncate text-base">{{ account.name }}</h2>
          <p class="text-soft">{{ t('account.verified', { ago: ago(account.verified_at) }) }}</p>
        </div>
        <UiButton v-if="!account.active" @click="accounts.use(account.id)">{{ t('account.use') }}</UiButton>
        <span v-else class="px-3 font-semibold text-accent-text">{{ t('account.active') }}</span>
        <UiButton
          icon
          variant="quiet"
          :loading="refreshing === account.id"
          :aria-label="t('account.refresh', { name: account.name })"
          :title="t('account.refresh', { name: account.name })"
          @click="refresh(account.id)"
        >
          <RefreshCw />
        </UiButton>
        <UiButton
          icon
          variant="quiet"
          :aria-label="t('account.sign_out', { name: account.name })"
          :title="t('account.sign_out', { name: account.name })"
          @click="accounts.remove(account.id)"
        >
          <LogOut />
        </UiButton>
      </li>
    </ul>
    <UiButton variant="primary" @click="accounts.askToSignIn()"><Plus /> {{ t('account.add') }}</UiButton>
  </div>
</template>
