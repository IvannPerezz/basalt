import type { SpringConfig } from './spring'

/** Every spring of the app. Adjust them here, never in a component. */
export const springs = {
  /** Layout changes, panels, reordering. */
  ui: { damping: 1, response: 0.3 },
  /** What takes the whole page. */
  scene: { damping: 1, response: 0.62 },
  /** Pointer down on a button. */
  down: { damping: 1, response: 0.12 },
  /** Release of a button. */
  press: { damping: 0.7, response: 0.25 },
  /** Menus, popovers, modals and toasts opening. */
  pop: { damping: 0.75, response: 0.35 },
  /** Tab pill, switches, chips, finished installs. */
  bouncy: { damping: 0.62, response: 0.42 },
  /** What marks the current option of a menu: it hardly goes past it. */
  slide: { damping: 0.82, response: 0.34 },
  /** Release of a drag, with the velocity of the pointer. */
  gesture: { damping: 0.8, response: 0.35 },
  /** Anything leaving. */
  exit: { damping: 1, response: 0.22 },
} satisfies Record<string, SpringConfig>

/** Same names for a design that is firm: short and without bounce. */
const firm: Record<keyof typeof springs, SpringConfig> = {
  ui: { damping: 1, response: 0.2 },
  scene: { damping: 1, response: 0.45 },
  down: { damping: 1, response: 0.06 },
  press: { damping: 1, response: 0.12 },
  pop: { damping: 1, response: 0.18 },
  bouncy: { damping: 1, response: 0.2 },
  slide: { damping: 1, response: 0.2 },
  gesture: { damping: 1, response: 0.28 },
  exit: { damping: 1, response: 0.12 },
}
const soft = { ...springs }

export type Feel = 'soft' | 'firm'
let feel: Feel = 'soft'
export const motionFeel = (): Feel => feel

export function setMotionFeel(next: Feel): void {
  feel = next
  Object.assign(springs, next === 'soft' ? soft : firm)
}

export type SpringName = keyof typeof springs
