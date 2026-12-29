<script setup lang="ts">
import { Earth, Play, Server } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { useFormat } from '../format'
import { commands, type RecentPlace } from '../ipc/bindings'
import { useInstances } from '../stores/instances'
import UiButton from '../ui/UiButton.vue'
import PlaceRow from './PlaceRow.vue'

/** Worlds and servers of any instance, to go back to them in one click. */
const { t } = useI18n()
const { ago } = useFormat()
const instances = useInstances()

const places = ref<RecentPlace[]>([])
const shown = computed(() =>
  places.value.flatMap((place) => {
    const instance = instances.byId(place.instance)
    return instance ? [{ ...place, of: instance }] : []
  }),
)
async function load(): Promise<void> {
  try {
    places.value = await commands.recentPlaces()
  } catch (error) {
    // Everything here is also in its instance.
    console.error(error)
  }
}
const refresh = () => void load()
onMounted(() => {
  refresh()
  addEventListener('focus', refresh)
})
onBeforeUnmount(() => removeEventListener('focus', refresh))
watch(() => instances.running.length, refresh)
</script>

<template>
  <section v-if="shown.length">
    <h2 class="mb-3 text-lg">{{ t('home.places') }}</h2>
    <ul class="overflow-hidden rounded-card bg-surface-2">
      <PlaceRow
        v-for="place in shown"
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
