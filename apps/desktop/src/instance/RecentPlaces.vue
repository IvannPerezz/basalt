<script setup lang="ts">
import { Earth, Play, Server } from '@lucide/vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import { useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import PlaceRow from './PlaceRow.vue'
import type { ShownPlace } from './recentPlaces'

/** Worlds and servers of any instance, to go back to them in one click. */
defineProps<{ places: readonly ShownPlace[] }>()
const { t } = useI18n()
const { ago } = useFormat()
const instances = useInstances()
</script>

<template>
  <section v-if="places.length">
    <h2 class="mb-3 text-lg">{{ t('home.places') }}</h2>
    <ul class="overflow-hidden rounded-card bg-surface-2">
      <PlaceRow
        v-for="place in places"
        :key="`${place.instance}/${Object.values(place.target).join('/')}`"
        :icon="place.icon"
        :fallback="place.target.type === 'world' ? Earth : Server"
        :title="place.name"
      >
        <RouterLink :to="{ name: 'instance', params: { id: place.instance } }">{{ place.of.name }}</RouterLink>
        · {{ ago(place.played) }}
        <template #actions>
          <UiButton
            :disabled="Boolean(place.of.activity)"
            :aria-label="t(place.target.type === 'world' ? 'worlds.play' : 'servers.play', { name: place.name })"
            @click="instances.play(place.instance, place.target)"
          >
            <Play /> {{ t('play.play') }}
          </UiButton>
        </template>
      </PlaceRow>
    </ul>
  </section>
</template>
