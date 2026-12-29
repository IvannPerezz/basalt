import { computed, ref, type WritableComputedRef } from 'vue'

/** A choice that is kept for the next time. The first value is the default. */
export function remembered<T extends string>(
  key: string,
  values: readonly [T, ...T[]],
): WritableComputedRef<T> {
  const saved = localStorage.getItem(key)
  const chosen = ref<string>(values.find((value) => value === saved) ?? values[0])
  return computed({
    get: () => chosen.value as T,
    set: (value) => {
      chosen.value = value
      localStorage.setItem(key, value)
    },
  })
}
