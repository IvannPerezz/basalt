import { createApp } from 'vue'

import App from './App.vue'
import { startAppearance } from './appearance'
import { i18n } from './i18n'
import './style.css'

document.documentElement.lang = i18n.global.locale.value
startAppearance()
createApp(App).use(i18n).mount('#app')
