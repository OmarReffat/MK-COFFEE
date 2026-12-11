import { authTransport } from './auth/transport'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { createAppRouter } from './router'
import { setLocale, syncDocumentLocale, t } from './localization'
import { sections } from './router/sections'
import { useErrorStore } from './stores/errors'

vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args?: {request: {type: string; request?: {type: string}}}) => {
    if (command === 'demo_status') return false
    if (args?.request.type === 'inventory') return { items: [], categories: [] }
    if (args?.request.request?.type === 'dashboard') return {
      sales: 0, purchases: 0, expenses: 0, previousSales: 0, gross: 0, discounts: 0, cancelled: 0, deleted: null, count: 0,
      trend: [], methods: [], modes: [], products: [], recent: [], shop: { available: 0, occupied: 0, takeaway: 0 }, stock: null, cash: null,
    }
    return { rows: [], total: 0, categories: [] }
  },
}))

let cleanup: (() => void) | undefined

afterEach(() => {
  cleanup?.()
  cleanup = undefined
  setLocale('ar')
  syncDocumentLocale()
})

async function mountApp() {
  const router = createAppRouter(createMemoryHistory())
  const pinia = createPinia()
  const root = document.createElement('div')
  const app = createApp(App).use(pinia).use(router)

  document.body.append(root)
  await router.isReady()
  app.provide(authTransport, async () => ({
    state: 'authenticated', permissions: sections.map(section => section.permission), user: { id: 'synthetic', username: 'tester', displayName: 'Test' },
  }))
  app.mount(root)
  await Promise.resolve()
  await nextTick()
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
  it('renders the purchase, expense and reporting workspaces', async () => {
    const { get, router } = await mountApp()

    for (const section of sections.filter(section => ['/purchases', '/expenses', '/reports'].includes(section.path))) {
      await router.push(section.path)
      expect(get('h1').textContent).toBe(t(section.title))
      expect(get('main').textContent).toContain(t('todayShop'))
      expect(get('nav [aria-current="page"]').textContent?.trim()).toBe(t(section.title))
    }

    await router.push('/unknown')
    expect(get('h1').textContent).toBe('الرئيسية')
  })

  it('closes mobile navigation after following a route', async () => {
    const { get, router } = await mountApp()
    const menu = get('.mobile-dock button')

    expect(menu.getAttribute('aria-expanded')).toBe('false')
    menu.click()
    await nextTick()
    expect(menu.getAttribute('aria-expanded')).toBe('true')

    await new Promise<void>((resolve) => {
      const removeHook = router.afterEach(() => {
        removeHook()
        resolve()
      })
      get('#secondary-navigation a[href="/inventory"]').click()
    })
    await nextTick()
    expect(router.currentRoute.value.path).toBe('/inventory')
    expect(menu.getAttribute('aria-expanded')).toBe('false')
  })

  it('shows and dismisses a generic error', async () => {
    const { root, get, pinia } = await mountApp()
    const errors = useErrorStore(pinia)
    expect(errors.report('router')).toBe('APP_NAVIGATION_FAILED')
    expect(errors.current).toEqual({ code: 'APP_NAVIGATION_FAILED', source: 'router' })
    await nextTick()
    expect(get('[role="alert"]').textContent).toBe('تعذر فتح الصفحة. حاول مرة أخرى.')
    get('[role="alert"] + button').click()
    await nextTick()
    expect(root.querySelector('[role="alert"]')).toBeNull()
  })
})

it('collapses and expands the rail while retaining named links', async () => {
  const { get } = await mountApp()
  const toggle = get('.desktop-toggle')
  expect(toggle.getAttribute('aria-expanded')).toBe('true')
  toggle.click()
  await nextTick()
  expect(toggle.getAttribute('aria-label')).toBe(t('expand'))
  expect(get('.app-layout').classList.contains('sidebar-collapsed')).toBe(true)
  expect(get('nav a[href="/pos"]').getAttribute('aria-label')).toBe(t('pos'))
  toggle.click()
  await nextTick()
  expect(toggle.getAttribute('aria-expanded')).toBe('true')
})

it('localizes rendered content and controls document direction independently of the route', async () => {
  const { get, router } = await mountApp()
  await router.push('/inventory')
  expect(get('h1').textContent).toBe('المخزون')
  setLocale('en')
  syncDocumentLocale()
  await nextTick()
  expect(document.documentElement.lang).toBe('en')
  expect(document.documentElement.dir).toBe('ltr')
  expect(get('h1').textContent).toBe('Inventory')
  expect(get('main').textContent).toContain('Inventory')
  expect(get('nav').getAttribute('aria-label')).toBe('Primary navigation')
  expect(router.currentRoute.value.path).toBe('/inventory')
})
