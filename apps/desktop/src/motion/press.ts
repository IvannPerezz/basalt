import type { ObjectDirective } from 'vue'

import { motionOf } from './motion'

const controllers = new WeakMap<HTMLElement, AbortController>()

/** Shrinks the element while it is pressed. The action still happens on release, inside it. */
export const vPress: ObjectDirective<HTMLElement> = {
  mounted(element) {
    const controller = new AbortController()
    controllers.set(element, controller)
    const { signal } = controller
    let held = false
    const down = () => void motionOf(element).to({ scale: 0.96 }, 'down')
    const up = () => void motionOf(element).to({ scale: 1 }, 'press')
    const release = () => {
      if (held) up()
      held = false
    }
    element.addEventListener(
      'pointerdown',
      (event) => {
        if (event.button !== 0 || element.matches(':disabled, [aria-disabled="true"]')) return
        held = true
        down()
        // The release can happen anywhere.
        addEventListener('pointerup', release, { once: true, signal })
        addEventListener('pointercancel', release, { once: true, signal })
      },
      { signal },
    )
    element.addEventListener('pointerleave', () => held && up(), { signal })
    element.addEventListener('pointerenter', () => held && down(), { signal })
  },
  beforeUnmount(element) {
    controllers.get(element)?.abort()
  },
}
