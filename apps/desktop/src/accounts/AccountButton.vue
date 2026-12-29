<script setup lang="ts">
import { Check, ChevronsUpDown, LogOut, Plus } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import { vPress } from '../motion'
import { useAccounts } from '../stores/accounts'
import UiButton from '../ui/UiButton.vue'
import UiPopover from '../ui/UiPopover.vue'
import AccountFace from './AccountFace.vue'

/** Who is playing. It opens the list of accounts, or the sign-in if there are none. */
defineProps<{ compact?: boolean }>()
const { t } = useI18n()
const accounts = useAccounts()
</script>

<template>
  <UiPopover :label="t('account.title')">
    <template #default="{ toggle, attrs }">
      <button
        v-press
        type="button"
        class="account"
        :class="{ compact }"
        v-bind="accounts.list.length ? attrs : {}"
        :aria-label="compact ? (accounts.active?.name ?? t('account.sign_in')) : undefined"
        @click="accounts.list.length ? toggle() : accounts.askToSignIn()"
      >
        <AccountFace :id="accounts.active?.id" :size="compact ? 24 : 40" />
        <template v-if="!compact">
          <span class="min-w-0 flex-1 text-left">
            <strong class="block truncate text-strong">
              {{ accounts.active?.name ?? t('account.sign_in') }}
            </strong>
            <span class="block truncate text-soft">
              {{ accounts.active ? t('account.microsoft') : t('account.needed') }}
            </span>
          </span>
          <ChevronsUpDown v-if="accounts.list.length" :size="16" class="text-soft" />
        </template>
      </button>
    </template>
    <template #panel="{ close }">
      <h2 class="mb-2 px-1">{{ t('account.title') }}</h2>
      <ul class="grid gap-1">
        <li v-for="account in accounts.list" :key="account.id" class="flex items-center gap-1">
          <button
            type="button"
            class="row"
            :aria-pressed="account.active"
            @click="accounts.use(account.id)"
          >
            <AccountFace :id="account.id" :size="30" />
            <span class="min-w-0 flex-1 truncate text-left font-semibold text-strong">{{ account.name }}</span>
            <Check v-if="account.active" :size="17" class="text-accent-text" />
          </button>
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
      <UiButton class="mt-2 w-full" @click="close(), accounts.askToSignIn()">
        <Plus /> {{ t('account.add') }}
      </UiButton>
    </template>
  </UiPopover>
</template>

<style scoped>
.account {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 12px;
  border-radius: var(--r-card);
  padding: 12px;
  background: var(--surface-3);
  transition: background-color 0.15s;
}
.account:hover {
  background: var(--surface-4);
}
.account.compact {
  width: auto;
  border-radius: 8px;
  padding: 2px;
  background: none;
}
.row {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  gap: 10px;
  border-radius: var(--r-item);
  padding: 6px;
}
.row:hover,
.row[aria-pressed='true'] {
  background: var(--plain-hover);
}
</style>
