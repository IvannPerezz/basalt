import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { commands, type RecentPlace } from '../ipc/bindings'
import { useInstances } from '../stores/instances'

/** Worlds and servers of any instance, the last one first. */
export function useRecentPlaces() {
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
  return shown
}
export type ShownPlace = ReturnType<typeof useRecentPlaces>['value'][number]
