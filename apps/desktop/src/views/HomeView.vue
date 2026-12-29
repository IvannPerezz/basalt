<script setup lang="ts">
import { Box, Plus, UserRound } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import InstanceCard from '../instance/InstanceCard.vue'
import InstanceIcon from '../instance/InstanceIcon.vue'
import InstancePlay from '../instance/InstancePlay.vue'
import RecentPlaces from '../instance/RecentPlaces.vue'
import { describe } from '../instance/loaders'
import { openCreate } from '../shell/dialogs'
import LoadGate from '../shell/LoadGate.vue'
import { useAccounts } from '../stores/accounts'
import { useInstances } from '../stores/instances'
import StateMessage from '../ui/StateMessage.vue'
import UiButton from '../ui/UiButton.vue'

const { t } = useI18n()
const { ago, duration } = useFormat()
const instances = useInstances()
const accounts = useAccounts()

const last = computed(() => instances.recent[0])
const others = computed(() => instances.recent.slice(1, 7))
</script>

<template>
  <div class="mx-auto grid max-w-5xl gap-6 p-6">
    <LoadGate>
      <section
        v-if="accounts.loaded && !accounts.list.length"
        class="flex flex-wrap items-center gap-4 rounded-card bg-surface-2 p-4"
      >
        <UserRound class="text-accent-text" />
        <p class="min-w-48 flex-1">{{ t('home.no_account') }}</p>
        <UiButton @click="accounts.askToSignIn()">{{ t('account.sign_in') }}</UiButton>
      </section>

      <StateMessage v-if="!last" :icon="Box" :title="t('library.empty')" :text="t('library.empty_help')">
        <UiButton variant="primary" @click="openCreate"><Plus /> {{ t('create.title') }}</UiButton>
      </StateMessage>

      <template v-else>
        <section>
          <h1 class="mb-3 text-xl">{{ t('home.continue') }}</h1>
          <article data-instance class="flex flex-wrap items-center gap-5 rounded-panel bg-surface-3 p-5">
            <InstanceIcon :instance="last" :size="84" />
            <div class="min-w-48 flex-1">
              <h2 class="truncate text-2xl">
                <RouterLink :to="{ name: 'instance', params: { id: last.id } }">{{ last.name }}</RouterLink>
              </h2>
              <p class="mt-1">{{ describe(last) }}</p>
              <p class="text-soft">
                {{
                  last.last_played
                    ? t('home.played', { ago: ago(last.last_played), time: duration(last.played_seconds) })
                    : t('instance.never')
                }}
              </p>
            </div>
            <InstancePlay :instance="last" />
          </article>
        </section>

        <RecentPlaces />

        <section v-if="others.length">
          <h2 class="mb-3 text-lg">{{ t('home.recent') }}</h2>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
            <InstanceCard v-for="instance in others" :key="instance.id" :instance />
          </div>
        </section>
      </template>
    </LoadGate>
  </div>
</template>
