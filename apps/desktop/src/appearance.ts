import { reactive, watchEffect } from 'vue'

import { setMotionFeel, setMotionLevel, type MotionLevel } from './motion'

/** Two candidates to choose from. The other one will be removed. */
export type Design = 'glass' | 'basalt'
export type Theme = 'system' | 'dark' | 'light' | 'oled'

/** How the app looks. Kept in memory until the settings exist. */
export const appearance = reactive({
  design: 'glass' as Design,
  theme: 'dark' as Theme,
  motion: 'full' as MotionLevel,
  /** No blur and no animations. */
  performance: false,
  windowButtons: 'mac' as 'mac' | 'windows',
})

const system = reactive({ light: false, reducedMotion: false })

function follow(query: string, key: keyof typeof system): void {
  const media = matchMedia(query)
  system[key] = media.matches
  media.addEventListener('change', (event) => {
    system[key] = event.matches
  })
}

export function startAppearance(): void {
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
