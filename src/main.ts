import { createPinia } from 'pinia'
import { createApp, watchEffect } from 'vue'
import '@fontsource-variable/cairo'
import './theme.css'
import App from './App.vue'
import { syncDocumentLocale, t } from './localization'
import { createAppRouter } from './router'
import { syncAppearance, useAppearance } from './stores/appearance'
import { useErrorStore } from './stores/errors'

const app = createApp(App)
const pinia = createPinia()
const router = createAppRouter()
const errors = useErrorStore(pinia)
syncAppearance(useAppearance(pinia))

app.config.errorHandler = () => { errors.report('vue') }
router.onError(() => { errors.report('router') })
window.addEventListener('error', (event) => {
  event.preventDefault()
  errors.report('window')
})
window.addEventListener('unhandledrejection', (event) => {
  event.preventDefault()
  errors.report('promise')
})

watchEffect(() => {
  syncDocumentLocale()
  const title = router.currentRoute.value.meta.title
  document.title = title ? `${t(title)} | MK COFFEE` : 'MK COFFEE'
})

app.use(pinia).use(router).mount('#app')
