import { reactive, watchEffect } from 'vue'

import { setMotionFeel, setMotionLevel, type MotionLevel } from './motion'

export type Design = 'glass' | 'basalt'
export type Theme = 'system' | 'dark' | 'light' | 'oled'

export interface Appearance {
  design: Design
  theme: Theme
  motion: MotionLevel
  /** No blur and no animations. */
  performance: boolean
  windowButtons: 'mac' | 'windows'
}

/** Every accepted value. The first one is the default. */
const choices: { [K in keyof Appearance]: readonly Appearance[K][] } = {
  design: ['glass', 'basalt'],
  theme: ['oled', 'dark', 'light', 'system'],
  motion: ['full', 'reduced', 'none'],
  performance: [false, true],
  windowButtons: ['mac', 'windows'],
}

/** Reads a saved appearance. Anything missing or unknown takes its default. */
export function parseAppearance(saved: string | null): Appearance {
  let values: Partial<Record<string, unknown>> = {}
  try {
    values = Object(JSON.parse(saved ?? '{}')) as typeof values
  } catch {
    // Damaged: the defaults are enough.
  }
  const pick = <K extends keyof Appearance>(key: K): Appearance[K] =>
    choices[key].find((value) => value === values[key]) ?? (choices[key][0] as Appearance[K])
  return {
    design: pick('design'),
    theme: pick('theme'),
    motion: pick('motion'),
    performance: pick('performance'),
    windowButtons: pick('windowButtons'),
  }
}

/** Only what is not the default, so a new default reaches whoever did not choose. */
export function changedAppearance(now: Appearance): Partial<Appearance> {
  const defaults = parseAppearance(null)
  const changed = Object.entries(now).filter(([key, value]) => value !== defaults[key as keyof Appearance])
  return Object.fromEntries(changed)
}

const KEY = 'appearance'

/** How the app looks. */
export const appearance = reactive<Appearance>(parseAppearance(null))

const system = reactive({ light: false, reducedMotion: false })

function follow(query: string, key: keyof typeof system): void {
  const media = matchMedia(query)
  system[key] = media.matches
  media.addEventListener('change', (event) => {
    system[key] = event.matches
  })
}

/** Read before the first paint, so the app never opens with another look. */
export function startAppearance(): void {
  Object.assign(appearance, parseAppearance(localStorage.getItem(KEY)))
  watchEffect(() => localStorage.setItem(KEY, JSON.stringify(changedAppearance(appearance))))
  follow('(prefers-color-scheme: light)', 'light')
  follow('(prefers-reduced-motion: reduce)', 'reducedMotion')
  watchEffect(() => {
    const { dataset } = document.documentElement
    dataset.design = appearance.design
    setMotionFeel(appearance.design === 'glass' ? 'soft' : 'firm')
    const fallback = system.light ? 'light' : 'dark'
    dataset.theme = appearance.theme === 'system' ? fallback : appearance.theme
    dataset.performance = String(appearance.performance)
    const wanted = appearance.performance ? 'none' : appearance.motion
    const level = wanted === 'full' && system.reducedMotion ? 'reduced' : wanted
    dataset.motion = level
    setMotionLevel(level)
  })
}
