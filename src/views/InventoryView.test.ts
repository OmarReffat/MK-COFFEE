import { expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { START_LOCATION, routeLocationKey } from 'vue-router'
import { invoke } from '@tauri-apps/api/core'
import { canAccess } from '../auth/permissions'
import InventoryView from './InventoryView.vue'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('opens damage for the linked item and limits deductions to unreserved stock', async () => {
  const item = { id: 'beans', name: 'Coffee', unit: 'g', physical: 100, reserved: 20, available: 80, active: true }
  const request = vi.mocked(invoke)
  request.mockResolvedValueOnce({ items: [item], categories: [] }).mockResolvedValueOnce([])
  const root = document.createElement('div')
  const app = createApp(InventoryView)
  app.provide(canAccess, permission => permission === 'inventory.adjust')
  app.provide(routeLocationKey, { ...START_LOCATION, query: { product: 'beans', adjust: 'damage' } })
  app.mount(root)
  try {
    const dialog = root.querySelectorAll('dialog')[1]!
    dialog.showModal = vi.fn()
    dialog.close = vi.fn()
    await vi.waitFor(() => expect(dialog.showModal).toHaveBeenCalled())
    const input = dialog.querySelector<HTMLInputElement>('input[type=number]')!
    input.value = '81'
    expect(input.validity.rangeOverflow).toBe(true)
    input.value = '30'
    input.dispatchEvent(new Event('input'))
    await nextTick()
    expect(dialog.textContent).toContain('50')
    const reason = dialog.querySelector<HTMLInputElement>('input:not([type])')!
    reason.value = 'Spoiled'
    reason.dispatchEvent(new Event('input'))
    request.mockResolvedValueOnce({ items: [{ ...item, available: 50, physical: 70 }], categories: [] }).mockResolvedValueOnce([])
    dialog.querySelector('form')!.dispatchEvent(new Event('submit'))
    expect(request).toHaveBeenCalledWith('shop_action', { request: expect.objectContaining({
      type: 'adjust', id: 'beans', kind: 'damage', quantity: 30, reason: 'Spoiled',
    }) })
    await vi.waitFor(() => expect(dialog.close).toHaveBeenCalled())
  } finally {
    app.unmount()
  }
})
