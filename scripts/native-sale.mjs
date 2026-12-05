import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'

export async function verifyNativeSale(evaluate) {
  const result = await evaluate(`(async () => {
    const invoke = (command, request) => globalThis.__TAURI_INTERNALS__.invoke(command, { request })
    const catalog = await invoke('catalog_action', { type: 'save_category', id: null, name: 'Synthetic drinks', active: true })
    const categoryId = catalog.categories.find(category => category.name === 'Synthetic drinks').id
    const products = await invoke('catalog_action', { type: 'save_product', id: null, name: 'Synthetic coffee', translatedName: null, categoryId,
      priceMinor: 5000, costMinor: 1800, active: true, image: { type: 'keep' } })
    const productId = products.products.find(product => product.name === 'Synthetic coffee').id
    const before = await invoke('table_action', { type: 'read' })
    const table = before.find(table => table.active && !table.outOfService)
    const tableId = table.id
    const id = ${JSON.stringify(randomUUID())}
    const order = await invoke('pos_action', { type: 'line', id, revision: 0, tableId, productId, quantity: 2 })
    const reopened = await invoke('pos_action', { type: 'view', tableId, orderId: null })
    const occupied = await invoke('table_action', { type: 'read' })
    const checkout = { type: 'checkout', id, revision: order.revision, method: 'cash', receivedMinor: 15000 }
    const invoice = await invoke('pos_action', checkout)
    const replay = await invoke('pos_action', checkout)
    const after = await invoke('table_action', { type: 'read' })
    const history = await invoke('pos_action', { type: 'invoices', number: invoice.number, method: null, before: null, date: null })
    return {
      reopened: reopened.id === id,
      occupied: occupied.some(table => table.id === tableId && table.orderTotalMinor === 10000),
      released: after.some(table => table.id === tableId && table.orderOpenedAt === null),
      total: invoice.totalMinor, change: invoice.changeMinor, replay: invoice.number === replay.number,
      invoices: history.length, invoiceNumber: invoice.number,
    }
  })()`)
  const { invoiceNumber, ...checks } = result
  assert.ok(invoiceNumber > 0)
  assert.deepEqual(checks, { reopened: true, occupied: true, released: true, total: 10_000, change: 5_000, replay: true, invoices: 1 })
  return invoiceNumber
}
