import { createPinia } from 'pinia'
import { createApp } from 'vue'
import '@fontsource-variable/cairo'
import './theme.css'
import App from './App.vue'
import { createAppRouter } from './router'
import { useErrorStore } from './stores/errors'

const app = createApp(App)
const pinia = createPinia()
const router = createAppRouter()
const errors = useErrorStore(pinia)

app.config.errorHandler = errors.reportUnexpected
router.onError(errors.reportUnexpected)
window.addEventListener('unhandledrejection', (event) => {
  event.preventDefault()
  errors.reportUnexpected()
})

app.use(pinia).use(router).mount('#app')
