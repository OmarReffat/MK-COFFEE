import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, nextTick } from 'vue'
import { createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { createAppRouter } from './router'
import { sections } from './router/sections'
import { useErrorStore } from './stores/errors'

let cleanup: (() => void) | undefined

afterEach(() => cleanup?.())

async function mountApp() {
  const router = createAppRouter(createMemoryHistory())
  const pinia = createPinia()
  const root = document.createElement('div')
  const app = createApp(App).use(pinia).use(router)

  document.body.append(root)
  await router.isReady()
  app.mount(root)
  cleanup = () => {
    app.unmount()
    root.remove()
  }

  function get<T extends HTMLElement = HTMLElement>(selector: string) {
    const element = root.querySelector<T>(selector)
    if (!element) throw new Error(`Missing element: ${selector}`)
    return element
  }

  return { root, get, router, pinia }
}

describe('application shell', () => {
  it('renders and labels every planned module when navigating', async () => {
    const { get, router } = await mountApp()

    for (const section of sections) {
      await router.push(section.path)
      expect(get('h1').textContent).toBe(section.title)
      expect(get('main').textContent).toContain('هذا القسم لم يُنفّذ بعد.')
      expect(get('nav [aria-current="page"]').textContent?.trim()).toBe(section.title)
    }

    await router.push('/unknown')
    expect(get('h1').textContent).toBe('الرئيسية')
  })

  it('closes mobile navigation after following a route', async () => {
    const { get, router } = await mountApp()
    const menu = get('button[aria-controls="app-navigation"]')

    expect(menu.getAttribute('aria-expanded')).toBe('false')
    menu.click()
    await nextTick()
    expect(menu.getAttribute('aria-expanded')).toBe('true')

    await new Promise<void>((resolve) => {
      const removeHook = router.afterEach(() => {
        removeHook()
        resolve()
      })
      get('nav a[href="/pos"]').click()
    })
    await nextTick()
    expect(router.currentRoute.value.path).toBe('/pos')
    expect(menu.getAttribute('aria-expanded')).toBe('false')
  })

  it('shows and dismisses a generic error', async () => {
    const { root, get, pinia } = await mountApp()
    useErrorStore(pinia).reportUnexpected()
    await nextTick()
    expect(get('[role="alert"]').textContent).toContain('حدث خطأ غير متوقع')
    get('[role="alert"] + button').click()
    await nextTick()
    expect(root.querySelector('[role="alert"]')).toBeNull()
  })
})
