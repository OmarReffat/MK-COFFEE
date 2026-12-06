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

export async function verifyNativeStock(evaluate, password) {
  const result = await evaluate(`(async () => {
    const invoke = (command, request) => globalThis.__TAURI_INTERNALS__.invoke(command, request)
    const act = (command, request) => invoke(command, { request })
    const secret = ${JSON.stringify(password)}
    const catalog = await act('catalog_action', { type: 'save_category', id: null, name: 'Synthetic stock scenario', active: true })
    const categoryId = catalog.categories.find(category => category.name === 'Synthetic stock scenario').id
    const create = async (name, productType, priceMinor, opening) => {
      const product = await act('catalog_action', { type: 'save_product', id: null, name, translatedName: null, categoryId,
        priceMinor, costMinor: null, active: true, image: { type: 'keep' }, stock: { productType, opening, minimum: 0, measureLabel: '' } })
      return product.products.find(entry => entry.name === name).id
    }
    const bottle = await create('Synthetic bottles', 'stock', 2500, 10)
    const beans = await create('Synthetic beans', 'weight', 80000, 2000)
    const drink = (await act('catalog_action', {type:'read'})).products.find(product => product.name === 'Synthetic coffee').id
    const tableId = (await act('table_action', {type:'read'})).find(table => table.active && !table.outOfService).id
    const id = ${JSON.stringify(randomUUID())}
    const line = (productId, quantity, revision) => act('pos_action', {type:'line',id,tableId,productId,quantity,revision})
    const first = await line(bottle, 2, 0)
    const second = await line(beans, 250, first.revision)
    const third = await line(drink, 1, second.revision)
    const balance = async () => {
      const rows = await act('stock_action', {type:'read'})
      return [bottle,beans].map(id => {
        const row = rows.find(entry => entry.productId === id)
        return [row.onHand,row.reserved,row.available]
      })
    }
    const reserved = await balance()
    const locked = await act('auth_action', {type:'lock'})
    let denied
    try { await act('stock_action', {type:'read'}) } catch (error) { denied = error }
    await act('auth_action',{type:'unlock',password:secret})
    const open = await act('pos_action',{type:'view',tableId,orderId:null})
    const request = {type:'checkout',id,revision:third.revision,method:'cash',receivedMinor:30000}
    const invoice = await act('pos_action',request)
    const paid = await balance()
    const before = await invoke('net_sales',{})
    const reverse = {request:{type:'reverse',number:invoice.number,delete:true,reason:'Synthetic deletion',restoreStock:true},password:secret}
    const deleted = await invoke('invoice_admin_action',reverse)
    await invoke('invoice_admin_action',reverse)
    const restored = await balance()
    const after = await invoke('net_sales',{})
    const visible = await act('pos_action',{type:'invoices',number:invoice.number,date:null,method:null,before:null})
    const admin = await invoke('invoice_admin_action',{request:{type:'deleted_invoice',number:invoice.number},password:null})
    const demoOn = await invoke('demo_action',{load:true,password:secret})
    const demoCatalog = await act('catalog_action',{type:'manage'})
    const demoAgain = await invoke('demo_action',{load:true,password:secret})
    const demoOff = await invoke('demo_action',{load:false,password:secret})
    await act('auth_action',{type:'login',username:'tester',password:secret})
    const production = await balance()
    const productionOnly = (await act('catalog_action',{type:'manage'})).products.length
    return { reserved,paid,restored,reopened:open.id===id,lock:locked.state,denied,subtotal:invoice.subtotalMinor,
      deleted:deleted.status,visible:visible.length,admin:admin.status,reversed:before-after,
      demoOn,demoAgain,demoOff,demoProducts:demoCatalog.products.length,production,productionOnly }
  })()`)
  assert.deepEqual(result, {
    reserved:[[10,2,8],[2000,250,1750]],paid:[[8,0,8],[1750,0,1750]],restored:[[10,0,10],[2000,0,2000]],
    reopened:true,lock:'screen_locked',denied:'locked',subtotal:30000,deleted:'deleted',visible:0,admin:'deleted',reversed:30000,
    demoOn:true,demoAgain:true,demoOff:false,demoProducts:50,production:[[10,0,10],[2000,0,2000]],productionOnly:3,
  })
}
