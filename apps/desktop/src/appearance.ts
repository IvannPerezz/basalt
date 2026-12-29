import { reactive, watchEffect } from 'vue'

import { setMotionLevel, type MotionLevel } from './motion'

export type Theme = 'system' | 'dark' | 'light' | 'oled'

/** How the app looks. Kept in memory until the settings exist. */
export const appearance = reactive({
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
    const fallback = system.light ? 'light' : 'dark'
    dataset.theme = appearance.theme === 'system' ? fallback : appearance.theme
    dataset.performance = String(appearance.performance)
    const wanted = appearance.performance ? 'none' : appearance.motion
    const level = wanted === 'full' && system.reducedMotion ? 'reduced' : wanted
    dataset.motion = level
    setMotionLevel(level)
  })
}
