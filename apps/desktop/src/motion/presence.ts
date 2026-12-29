import { nextTick, ref, watch, type Ref } from 'vue'

import { motionLevel, motionOf, type Values } from './motion'

const SHOWN: Values = { x: 0, y: 0, scale: 1, opacity: 1 }

/**
 * Keeps an element mounted while it leaves. Opening it again halfway turns the same element
 * around instead of creating another one.
 */
export function usePresence(
  open: Readonly<Ref<boolean>>,
  element: Readonly<Ref<HTMLElement | null>>,
  hidden: () => Values,
  onMounted?: (element: HTMLElement) => void,
): Ref<boolean> {
  const mounted = ref(false)
  watch(
    open,
    async (isOpen) => {
      if (isOpen) {
        const fresh = !mounted.value
        mounted.value = true
        await nextTick()
        if (!element.value || !open.value) return
        const motion = motionOf(element.value)
        if (fresh) {
          onMounted?.(element.value)
          motion.set(from(hidden()))
        }
        void motion.to(pick(SHOWN, hidden()), 'pop')
      } else if (element.value) {
        const finished = await motionOf(element.value).to(from(hidden()), 'exit')
        if (finished && !open.value) mounted.value = false
      } else {
        mounted.value = false
      }
    },
    { immediate: true },
  )
  return mounted
}

/** With less motion things only fade, in place. */
function from(hidden: Values): Values {
  return motionLevel() === 'full' ? hidden : { opacity: hidden.opacity ?? 0 }
}

function pick(values: Values, like: Values): Values {
  return Object.fromEntries(Object.entries(values).filter(([key]) => key in like))
}
