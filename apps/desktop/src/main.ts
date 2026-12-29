import { createPinia } from 'pinia'
import { createApp } from 'vue'

import App from './App.vue'
import { startAppearance } from './appearance'
import { i18n, startLanguage } from './i18n'
import { router } from './router'
import './style.css'

async function start(): Promise<void> {
  // A normal browser has no engine, so development shows examples there.
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
    const { startExamples } = await import('./gallery/examples')
    startExamples()
  }
  startLanguage()
  startAppearance()
  createApp(App).use(createPinia()).use(router).use(i18n).mount('#app')
}
void start()
