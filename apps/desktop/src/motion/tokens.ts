import type { SpringConfig } from './spring'

/** Every spring of the app. Adjust them here, never in a component. */
export const springs = {
  /** Layout changes, panels, reordering. */
  ui: { damping: 1, response: 0.3 },
  /** Pointer down on a button. */
  down: { damping: 1, response: 0.12 },
  /** Release of a button. */
  press: { damping: 0.7, response: 0.25 },
  /** Menus, popovers, modals and toasts opening. */
  pop: { damping: 0.75, response: 0.35 },
  /** Tab pill, switches, chips, finished installs. */
  bouncy: { damping: 0.62, response: 0.42 },
  /** Release of a drag, with the velocity of the pointer. */
  gesture: { damping: 0.8, response: 0.35 },
  /** Anything leaving. */
  exit: { damping: 1, response: 0.22 },
} satisfies Record<string, SpringConfig>

export type SpringName = keyof typeof springs
