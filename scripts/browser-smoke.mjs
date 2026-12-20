import assert from 'node:assert/strict'
import { URL } from "node:url"
import { mkdir, readFile } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'
import process from 'node:process'
import { chromium } from 'playwright-core'

const origin = 'https://mk-coffee.test'
const dist = resolve('dist')
const config = JSON.parse(await readFile('src-tauri/tauri.conf.json', 'utf8'))
const types = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.webp': 'image/webp', '.svg': 'image/svg+xml', '.woff2': 'font/woff2',
}

const screenshots = process.env.MK_SCREENSHOT_DIR
if (screenshots) await mkdir(screenshots, { recursive: true })

const browser = await chromium.launch({ executablePath: process.env.MK_CHROMIUM_PATH })
try {
  for (const width of [1440, 390, 320]) {
    const context = await browser.newContext({ offline: true, viewport: { width, height: 800 } })
    const failures = []
    await context.route('**/*', async (route) => {
      const url = new URL(route.request().url())
      if (url.origin !== origin) {
        failures.push('External request attempted')
        await route.abort()
        return
      }
      const path = resolve(dist, '.' + (url.pathname === '/' ? '/index.html' : url.pathname))
      assert.ok(path.startsWith(dist + sep))
      await route.fulfill({
        body: await readFile(path),
        contentType: types[extname(path)] ?? 'application/octet-stream',
        headers: { 'content-security-policy': config.app.security.csp },
      })
    })
    const page = await context.newPage()
    await page.addInitScript(() => {
      const parameters = new URL(globalThis.location.href).searchParams
      let state = parameters.get('auth') ?? 'authenticated'
      const cashier = parameters.get('role') === 'cashier'
      const clerk = parameters.get('role') === 'clerk'
      const stockReader = parameters.get('role') === 'stock-reader'
      const user = { id: 'fixture', username: 'tester', displayName: cashier || clerk || stockReader ? 'موظف التجربة' : 'مالك التجربة' }
      const permissions = clerk ? ['inventory.read', 'inventory.adjust'] : stockReader ? ['inventory.read'] : cashier ? ['pos.sell', 'tables.manage', 'products.read', 'invoices.read'] : [
        'pos.sell', 'tables.manage', 'products.read', 'inventory.read', 'purchases.read',
        'expenses.read', 'reports.sales.read', 'settings.manage', 'backup.restore', 'tables.configure', 'invoices.read', 'pos.discount', 'pos.cancel', 'products.manage', 'inventory.adjust', 'demo.manage', 'invoices.admin', 'purchases.manage', 'expenses.manage', 'cash.manage', 'reports.profit.read',
      ]
      let tables = Array.from({ length: 8 }, (_, index) => ({
        id: String(index + 1), name: 'ترابيزة ' + (index + 1), number: index + 1, active: true,
        outOfService: false, createdAt: '2026-01-01T00:00:00Z', updatedAt: '2026-01-01T00:00:00Z',
      }))
      const products = [
        { id: 'fixture-coffee', name: 'قهوة التجربة', translatedName: 'Synthetic coffee', priceMinor: 5000 },
        { id: 'fixture-tea', name: 'شاي التجربة', translatedName: 'Synthetic tea', priceMinor: 3500 },
      ].map(entry => ({ ...entry, categoryId: 'synthetic', active: true, image: null }))
      const fixtureBeans = { productId: 'fixture-beans', name: 'بن التجربة', productType: 'weight', onHand: 2000, reserved: 250, available: 1750, minimum: 250, measureLabel: '' }
      products.push({id: 'fixture-beans', name: 'بن التجربة', translatedName: 'Synthetic beans', priceMinor: 80000, categoryId: 'synthetic', active: true, image: null, productType: 'weight', stock: fixtureBeans})
      const categories = [{ id: 'synthetic', name: 'مشروبات التجربة', active: true }]
      const issuedAt = '2026-01-01T00:00:00Z'
      let physical = 2000
      const movements = [{kind:'opening',quantity:2000,previous:0,resulting:2000,actor:user.displayName,reason:'رصيد افتتاحي',recordedAt:issuedAt,cost:null}]
      let order = null
      let invoice = null
      Object.defineProperty(globalThis, '__TAURI_INTERNALS__', {
        value: {
          invoke: async (command, { request } = {}) => {
            if (command === 'auth_action') {
              if (request.type === 'login') throw 'invalid_credentials'
              if (request.type === 'lock') state = 'screen_locked'
              if (request.type === 'unlock') {
                if (request.password !== 'synthetic-unlock') throw 'invalid_credentials'
                state = 'authenticated'
              }
              if (request.type === 'logout') state = 'locked'
              if (state === 'screen_locked') return { state, user, roles: ['owner'] }
              return { state, permissions, user }
            }
            if (command === 'demo_status') return false
            if (command === 'net_sales') return invoice?.totalMinor ?? 0
            if (command === 'shop_action') {
              const stock = { categories: [{ id: 'beans', name: 'البن', translated: 'Coffee beans', active: true }], items: [{
                id: 'beans-stock', productId: 'fixture-beans', name: fixtureBeans.name, translated: 'Synthetic beans', unit: 'g',
                categoryId: 'beans', physical, reserved: 250, available: physical - 250, minimum: 2000, notes: '', active: true, packageSize: 1000,
                averageCostMicro: 25000000, enabled: true, optionalExtra: false,
              }] }
              if (request.type === 'inventory') return stock
              if (request.type === 'search') return request.query === '1'
                ? [{kind:'invoices',id:'1',name:'#1',date:null}] : []
              if (request.type === 'movements') return movements
              if (request.type === 'adjust' && request.kind === 'waste') {
                if (!permissions.includes('inventory.adjust')) throw 'forbidden'
                if (!request.reason.trim() || request.quantity <= 0 || request.quantity > physical - 250) throw 'invalid_stock'
                movements.unshift({kind:'waste',quantity:-request.quantity,previous:physical,resulting:physical-request.quantity,actor:user.displayName,reason:request.reason,recordedAt:issuedAt,cost:request.quantity*25})
                physical -= request.quantity
                return { ...stock, items: stock.items.map(row => ({...row, physical, available: physical-250})) }
              }
              if (request.type === 'archive') {
                if (request.request.type === 'inspect') return []
                if (request.request.type === 'list') return [{
                  id:'archived-fixture',kind:'product',name:'Archived synthetic tea',reason:'Test archive',date:issuedAt,
                }]
              }
              if (request.type === 'monthly') {
                if (request.request.type === 'users') return [{id:user.id,name:user.displayName,enabled:true,canCharge:true}]
                if (request.request.type === 'statement') return {
                  name:user.displayName,month:request.request.month,opening:0,consumption:35000,payments:10000,outstanding:25000,
                  lines:[{number:1,date:issuedAt,status:'paid',name:'Synthetic consumption',quantity:20,measure:'each',unitCost:300,cost:6000}],
                  settlements:[{id:'settlement-fixture',date:issuedAt,amount:10000,method:'cash'}],
                }
              }
              if (request.type === 'ingredients') return { ...stock, lines: [{itemId:'beans-stock',quantity:8,condition:'always'}] }
              if (request.type === 'finance') {
                const entry = request.request
                if (entry.type === 'dashboard') return {
                  sales:100000,gross:100000,discounts:0,count:5,cancelled:0,deleted:0,purchases:40000,expenses:10000,
                  previousSales:85000,knownCogs:30000,unknownCosts:0,unknownLosses:0,grossProfit:70000,netProfit:60000,
                  waste:0,unrecovered:0,trend:[{label:'10:00',amount:30000},{label:'12:00',amount:70000}],
                  methods:[{label:'cash',amount:100000}],modes:[{label:'dine_in',amount:100000}],products:[],
                  shop:{available:6,occupied:2,takeaway:1},stock,recent:[],
                  cash:{opening:0,received:100000,paid:50000,expected:50000,actual:null,difference:null,net:50000,movements:[]},
                }
                if (entry.type === 'purchases') return {rows: [{id:'purchase-fixture',date:entry.from,amount:40000,method:'cash',
                  supplier:'توريدات التجربة · Demo supplies',notes:'',cancelledAt:null}],total:40000}
                if (entry.type === 'expenses') return {rows:[],total:10000,categories:[{id:'rent',name:'الإيجار',translated:'Rent',active:true}]}
              }
              throw new Error('Unexpected shop test command')
            }
            if (command === 'stock_action') return request.type === 'movements'
              ? [{id:'opening-fixture',kind:'opening',quantity:2000,previous:0,resulting:2000,actor:user.displayName,reason:'opening',recordedAt:issuedAt}]
              : [fixtureBeans]
            if (command === 'invoice_admin_action') {
              if (request.type === 'preview') return { financialReversalMinor: invoice.totalMinor, items: [{ name: 'بن التجربة', quantity: 250, measure: 'gram' }] }
              if (request.type === 'deleted_invoice') return invoice
              if (request.type === 'deleted_history') return [invoice]
              invoice = { ...invoice, status: request.delete ? 'deleted' : 'cancelled' }
              return invoice
            }
            if (command === 'catalog_action') return { categories, products }
            if (command === 'print_receipt') throw 'print_unavailable'
            if (command === 'pos_action') {
              if (request.type === 'view') return order
              if (request.type === 'open_orders') return order ? [order] : []
              if (request.type === 'invoice') return invoice
              if (request.type === 'invoices') return invoice ? [invoice] : []
              if (request.type === 'checkout') {
                if (request.method === 'cash' && request.receivedMinor < order.totals.totalMinor) throw 'insufficient_cash'
                invoice = { ...order.totals, lines: order.lines.map(line => ({ ...line })), number: 1, issuedAt,
                  cashierName: user.displayName, tableNumber: order.tableNumber, tableName: order.tableName,
                  method: request.method, receivedMinor: request.receivedMinor,
                  changeMinor: request.method === 'cash' ? request.receivedMinor - order.totals.totalMinor : null,
                }
                order = null
                return invoice
              }
              if (request.type === 'line') {
                const table = tables.find(table => table.id === request.tableId)
                order ??= { id: request.id, revision: 0, tableId: request.tableId, tableName: table?.name ?? null,
                  tableNumber: table?.number ?? null, openedAt: issuedAt, note: '', lines: [], discountKind: 'none', discountValue: 0 }
                const product = products.find(product => product.id === request.productId)
                order.lines = order.lines.filter(line => line.productId !== request.productId)
                if (request.quantity > 0) order.lines.push({ productId: product.id, name: product.name, translatedName: product.translatedName,
                  quantity: request.quantity, unitPriceMinor: product.priceMinor, totalMinor: request.quantity * product.priceMinor })
              }
              if (request.type === 'note') order.note = request.note
              if (request.type === 'discount') {
                order.discountKind = request.kind
                order.discountValue = request.value
              }
              const subtotalMinor = order.lines.reduce((sum, line) => sum + line.totalMinor, 0)
              const discountMinor = order.discountValue
              order.totals = { subtotalMinor, discountMinor, totalMinor: subtotalMinor - discountMinor }
              order.revision++
              return JSON.parse(JSON.stringify(order))
            }
            if (command === 'table_action') {
              const table = tables.find(row => row.id === request.id)
              if (request.type === 'save') {
                if (tables.some(row => row.id !== request.id && row.number === request.number)) throw 'duplicate_table_number'
                if (table) Object.assign(table, { name: request.name, number: request.number })
                else tables.push({ ...tables[0], id: String(request.number), name: request.name, number: request.number })
              }
              if (request.type === 'set_service') table.outOfService = request.outOfService
              if (request.type === 'set_active') table.active = request.active
              if (request.type === 'delete') tables = tables.filter(row => row !== table)
              return tables.map(row => ({ ...row }))
            }
            if (command === 'admin_action' && request.type === 'read') {
              return { users: [{ ...user, active: true, roles: ['owner'] }], roles: ['owner'], inactivitySeconds: 300 }
            }
            if (command === 'admin_action' && request.type === 'save_user') {
              if (request.username === 'taken') throw 'duplicate_username'
              if (request.username === 'staff._-' && request.roles.includes('owner') && request.password.length > 0) return
            }
            throw new Error('Unexpected test command')
          },
        },
      })
    })
    page.on('pageerror', () => failures.push('Uncaught browser error'))
    page.on('console', (message) => {
      if (message.type() === 'error') failures.push('Browser console error')
    })
    if (width === 390) {
      const cdp = await context.newCDPSession(page)
      await cdp.send('Emulation.setSafeAreaInsetsOverride', {
        insets: { top: 32, right: 16, bottom: 20, left: 16 },
      })
    }
    await page.goto(origin)
    const main = page.getByRole('main')
    const nav = page.locator(width < 768 ? '#secondary-navigation' : '#app-navigation')
    const menu = page.getByRole('button', { name: 'المزيد' })
    await page.getByRole('heading', { name: 'الرئيسية' }).waitFor()
    assert.equal(await page.locator('html').getAttribute('dir'), 'rtl')
    assert.equal(await page.evaluate(async () => {
      await document.fonts.ready
      return [...document.fonts].some((font) => font.family.includes('Cairo') && font.status === 'loaded')
    }), true)
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    if (width === 390) {
      const insets = await page.locator('.app-layout').evaluate((element) => {
        const style = getComputedStyle(element)
        return [style.paddingTop, style.paddingRight, style.paddingBottom, style.paddingLeft]
      })
      assert.deepEqual(insets, ['32px', '16px', '20px', '16px'])
      const dock = await page.locator('.mobile-dock').boundingBox()
      assert.equal(dock.y + dock.height, 780)
      assert.ok((await page.locator('.shell-header').boundingBox()).y >= 32)
    }

    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    assert.equal(await main.evaluate((element) => element === document.activeElement), true)

    if (width < 768) {
      assert.equal(await nav.isVisible(), false)
      await menu.focus()
      await page.keyboard.press('Enter')
      assert.equal(await nav.locator('a').first().evaluate((element) => element === document.activeElement), true)
      await page.keyboard.press('Escape')
      assert.equal(await nav.isVisible(), false)
      assert.equal(await menu.evaluate((element) => element === document.activeElement), true)
      await menu.click()
    } else {
      const toggle = page.locator('.desktop-toggle')
      const expandedWidth = (await nav.boundingBox()).width
      await toggle.focus()
      await page.keyboard.press('Space')
      assert.equal(await toggle.getAttribute('aria-expanded'), 'false')
      assert.ok((await nav.boundingBox()).width < expandedWidth)
      await toggle.click()
      assert.equal((await nav.boundingBox()).width, expandedWidth)
    }

    await nav.getByRole('link', { name: 'المخزون' }).click()
    await main.getByRole('heading', { name: 'المخزون' }).waitFor()
    assert.equal(await main.evaluate((element) => element === document.activeElement), true)
    assert.equal(await main.locator(':scope > div').evaluate((element) => getComputedStyle(element).maxWidth), 'none')
    if (width < 768) assert.equal(await nav.isVisible(), false)
    await page.goBack()
    await main.getByRole('heading', { name: 'الرئيسية' }).waitFor()
    await page.goto(origin + '/#/unknown')
    await page.waitForURL(origin + '/#/')
    await page.goto(origin + '/#/tables')
    const tableGrid = page.locator('.table-grid')
    const modal = page.getByRole('dialog')
    const action = (name) => tableGrid.getByRole('button', { name: 'إجراءات الطاولة — ' + name })
    const card = (name) => tableGrid.locator('article').filter({ has: page.getByRole('heading', { name }) })
    async function assertTableLayout() {
      await tableGrid.locator('li').last().waitFor()
      assert.equal(await tableGrid.locator('li').count(), 8)
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
      assert.equal(await page.getByRole('button', { name: 'مشغولة 0' }).count(), 1)
    }
    async function capture(theme) {
      if (!screenshots || width === 320) return
      await page.evaluate(() => document.fonts.ready.then(() => true))
      await page.evaluate(() => document.activeElement?.blur())
      await page.mouse.move(0, 0)
      await page.screenshot({ path: resolve(screenshots, 'tables-' + (width === 1440 ? 'desktop' : 'mobile') + '-' + theme + '.png') })
    }
    await assertTableLayout()
    await capture('light')
    await page.getByRole('button', { name: 'الوضع الداكن' }).click()
    await page.reload()
    assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark')
    await assertTableLayout()
    await capture('dark')

    await action('ترابيزة 1').click()
    await modal.waitFor()
    await page.goBack()
    await modal.waitFor({ state: 'hidden' })
    assert.equal(await action('ترابيزة 1').evaluate(element => element === document.activeElement), true)
    await action('ترابيزة 1').click()
    await modal.getByRole('button', { name: 'إخراج من الخدمة' }).click()
    await modal.waitFor({ state: 'hidden' })
    await card('ترابيزة 1').getByText('خارج الخدمة').waitFor()
    await page.getByRole('button', { name: 'خارج الخدمة 1' }).click()
    assert.equal(await tableGrid.locator('li').count(), 1)

    if (width === 1440) {
      await page.getByRole('button', { name: 'كل الطاولات 8' }).click()
      await page.getByRole('button', { name: 'إضافة طاولة' }).click()
      const number = modal.getByRole('textbox', { name: 'رقم الطاولة' })
      const tableName = modal.getByRole('textbox', { name: 'الاسم المعروض' })
      await modal.getByRole('button', { name: 'حفظ' }).click()
      await modal.getByText(/أدخل رقمًا صحيحًا/).waitFor()
      await number.fill('١')
      await tableName.fill('طاولة اختبار')
      await modal.getByRole('button', { name: 'حفظ' }).click()
      await modal.getByText('رقم الطاولة مستخدم بالفعل.').waitFor()
      assert.equal(await tableName.inputValue(), 'طاولة اختبار')
      await number.fill('٩')
      await modal.getByRole('button', { name: 'حفظ' }).click()
      await modal.waitFor({ state: 'hidden' })
      await action('طاولة اختبار').click()
      await modal.getByRole('button', { name: 'تعديل الطاولة' }).click()
      await tableName.fill('اسم معدل')
      await modal.getByRole('button', { name: 'حفظ' }).click()
      await modal.waitFor({ state: 'hidden' })
      await action('اسم معدل').click()
      await modal.getByRole('button', { name: 'إيقاف الطاولة' }).click()
      await modal.getByText(/ستظهر الطاولة خارج الخدمة/).waitFor()
      await modal.getByRole('button', { name: 'إيقاف الطاولة' }).click()
      await modal.waitFor({ state: 'hidden' })
      await card('اسم معدل').getByText('غير نشطة').waitFor()
      await action('اسم معدل').click()
      await modal.getByRole('button', { name: 'إعادة تفعيل الطاولة' }).click()
      await modal.waitFor({ state: 'hidden' })
      await action('اسم معدل').click()
      await modal.getByRole('button', { name: 'حذف الطاولة' }).click()
      await modal.getByText(/سيُحذف إعداد الطاولة نهائيًا/).waitFor()
      await modal.getByRole('button', { name: 'حذف الطاولة' }).click()
      await modal.waitFor({ state: 'hidden' })
      await card('اسم معدل').waitFor({ state: 'hidden' })
    }

    await page.goto(origin + '/?role=cashier#/tables')
    await tableGrid.locator('li').last().waitFor()
    assert.equal(await page.getByRole('button', { name: 'إضافة طاولة' }).count(), 0)
    await action('ترابيزة 1').click()
    assert.equal(await modal.getByRole('button', { name: 'تعديل الطاولة' }).count(), 0)
    await modal.getByRole('button', { name: 'إخراج من الخدمة' }).click()
    await modal.waitFor({ state: 'hidden' })
    await page.getByRole('button', { name: 'اللغة: English' }).click()
    await main.getByRole('heading', { name: 'Tables', exact: true }).waitFor()
    await card('ترابيزة 1').getByText('Out of service').waitFor()
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    await page.getByRole('button', { name: 'Language: العربية' }).click()

    await page.goto(origin + '/?role=cashier#/settings')
    await main.getByRole('heading', { name: 'الرئيسية' }).waitFor()
    assert.equal(await page.getByRole('link', { name: 'الإعدادات' }).count(), 0)
    assert.equal(await page.getByRole('heading', { name: 'نظرة على المبيعات' }).count(), 0)
    await page.getByRole('button', { name: 'اللغة: English' }).click()
    await page.reload()
    await main.getByRole('heading', { name: 'Home' }).waitFor()
    assert.equal(await page.locator('html').getAttribute('dir'), 'ltr')
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    await page.getByRole('button', { name: 'Language: العربية' }).click()
    await page.getByRole('button', { name: 'الوضع الفاتح' }).click()
    if (width === 1440) {
      await page.goto(origin + '/#/')
      await page.locator('.profile summary').click()
      await page.getByRole('link', { name: 'تغيير كلمة المرور' }).click()
      await main.getByRole('heading', { name: 'تغيير كلمة المرور' }).waitFor()
      await main.getByRole('link', { name: 'العودة إلى الرئيسية' }).click()
      await main.getByRole('heading', { name: 'الرئيسية' }).waitFor()
      await page.goto(origin + '/#/inventory')
      await page.locator('.profile summary').click()
      await page.getByRole('button', { name: 'قفل التطبيق' }).click()
      await main.getByRole('heading', { name: 'فتح التطبيق' }).waitFor()
      assert.equal(await page.locator('#app-navigation').count(), 0)
      const password = main.locator('input[name=password]')
      await password.fill('wrong')
      await main.getByRole('button', { name: 'فتح التطبيق' }).click()
      await main.getByRole('alert').waitFor()
      await password.fill('synthetic-unlock')
      await main.getByRole('button', { name: 'فتح التطبيق' }).click()
      await main.getByRole('heading', { name: 'المخزون' }).waitFor()
    }

    await page.goto(origin + '/?role=stock-reader#/inventory')
    await main.getByRole('button', {name:'بن التجربة',exact:true}).waitFor()
    assert.equal(await main.getByRole('button', {name:'تسجيل هالك'}).count(), 0)
    await page.goto(origin + '/?role=clerk#/inventory')
    const wasteCard = main.locator('li').filter({has:page.getByRole('button', {name:'بن التجربة',exact:true})})
    await wasteCard.getByRole('button', {name:'تسجيل هالك'}).click()
    const wasteDialog = page.getByRole('dialog', {name:'تسجيل هالك'})
    await wasteDialog.getByRole('heading', {name:'بن التجربة'}).waitFor()
    assert.equal(await wasteDialog.getByRole('combobox').inputValue(), 'waste')
    const wasteQuantity = wasteDialog.getByRole('spinbutton')
    await wasteQuantity.fill('1751')
    assert.equal(await wasteQuantity.evaluate(input => input.validity.rangeOverflow), true)
    await wasteQuantity.fill('10')
    const wasteReason = wasteDialog.getByRole('textbox')
    assert.equal(await wasteReason.evaluate(input => input.validity.valueMissing), true)
    await wasteReason.fill('Synthetic waste')
    await wasteDialog.getByRole('button', {name:'حفظ'}).click()
    await wasteDialog.waitFor({state:'hidden'})
    await main.getByText('Synthetic waste', {exact:false}).waitFor()
    await wasteCard.getByText('1740', {exact:false}).waitFor()
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)

    await page.goto(origin + '/?role=cashier#/pos')
    await main.getByRole('button', { name: /قهوة التجربة/ }).click()
    await main.getByRole('button', { name: 'إتمام الدفع' }).click()
    const cashierCheckout = page.getByRole('dialog', { name: 'إتمام الدفع' })
    await cashierCheckout.getByRole('button', { name: 'تطبيق الخصم' }).click()
    const cashierDiscount = page.getByRole('dialog', { name: 'تطبيق الخصم' })
    await cashierDiscount.getByRole('combobox').selectOption('fixed')
    await cashierDiscount.getByRole('textbox').fill('10')
    await cashierDiscount.getByRole('button', { name: 'حفظ' }).click()
    await cashierDiscount.waitFor({ state: 'hidden' })
    await cashierCheckout.getByRole('textbox', { name: 'المبلغ المستلم' }).fill('40')
    await cashierCheckout.getByRole('button', { name: 'تأكيد الدفع' }).click()
    await page.locator('.receipt').waitFor()
    await page.goto(origin + '/#/pos')
    const coffee = main.getByRole('button', { name: /قهوة التجربة/ })
    await coffee.click()
    await main.getByRole('button', { name: 'زيادة الكمية قهوة التجربة' }).click()
    await main.getByRole('button', { name: /شاي التجربة/ }).click()
    await main.getByRole('button', { name: 'تطبيق الخصم' }).click()
    const discountModal = page.getByRole('dialog', { name: 'تطبيق الخصم' })
    await discountModal.getByRole('combobox').selectOption('fixed')
    await discountModal.getByRole('textbox').fill('١٠')
    await discountModal.getByRole('button', { name: 'حفظ' }).click()
    await discountModal.waitFor({ state: 'hidden' })
    await main.getByRole('button', { name: 'حفظ الطلب' }).click()
    await main.getByText('تم حفظ الطلب.').waitFor()
    await main.getByRole('link', { name: /فتح الطلب/ }).click()
    await main.getByRole('button', { name: 'إتمام الدفع' }).waitFor()
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    async function posScreenshot(scene) {
      if (!screenshots || width === 320) return
      await page.evaluate(() => document.fonts.ready.then(() => true))
      await page.screenshot({ path: resolve(screenshots, scene + '-' + (width === 1440 ? 'desktop' : 'mobile') + '.png'), animations: 'disabled' })
    }
    await posScreenshot('pos-cream')
    await main.getByRole('button', { name: /بن التجربة/ }).click()
    const weightDialog = page.getByRole('dialog', { name: /اختيار الوزن/ })
    await weightDialog.getByRole('button', { name: '250 جم' }).click()
    await weightDialog.getByRole('combobox').selectOption({ label: 'كجم' })
    await weightDialog.getByRole('textbox').fill('٠٫٢٥٠')
    await posScreenshot('weight-selector')
    await weightDialog.getByRole('button', { name: 'إغلاق' }).click()
    await page.getByRole('button', { name: 'الوضع الداكن' }).click()
    await posScreenshot('pos-espresso')
    await main.getByRole('button', { name: 'إتمام الدفع' }).click()
    const checkout = page.getByRole('dialog', { name: 'إتمام الدفع' })
    const cash = checkout.getByRole('textbox', { name: 'المبلغ المستلم' })
    await cash.fill('100')
    await checkout.getByRole('button', { name: 'تأكيد الدفع' }).click()
    await checkout.getByRole('alert').waitFor()
    assert.equal(await cash.inputValue(), '100')
    await cash.fill('150')
    await posScreenshot('checkout')
    await checkout.getByRole('button', { name: 'تأكيد الدفع' }).click()
    const receipt = page.locator('.receipt')
    await receipt.waitFor()
    await main.getByRole('combobox', { name: 'عرض الورق' }).selectOption('58')
    assert.equal(await receipt.getAttribute('data-width'), '58')
    await posScreenshot('receipt-arabic-58')
    if (screenshots && width === 1440) {
      const pdf = await page.pdf({ path: resolve(screenshots, 'synthetic-receipt-58mm.pdf'), preferCSSPageSize: true })
      assert.ok(pdf.length > 1024)
    }
    await page.getByRole('button', { name: 'اللغة: English' }).click()
    await main.getByRole('combobox', { name: 'Paper width' }).selectOption('80')
    await receipt.getByText('Synthetic coffee').waitFor()
    await posScreenshot('receipt-english-80')
    if (screenshots && width === 1440) {
      const pdf = await page.pdf({ path: resolve(screenshots, 'synthetic-receipt-80mm.pdf'), preferCSSPageSize: true })
      assert.ok(pdf.length > 1024)
    }
    await main.getByRole('button', { name: 'Print or save PDF' }).click()
    await main.getByText(/Could not open printing/).waitFor()
    await main.getByRole('button', { name: 'Cancel invoice' }).click()
    const administrative = page.getByRole('dialog', { name: 'Cancel invoice' })
    await administrative.getByText('Net sales reduction', { exact: false }).waitFor()
    await posScreenshot('invoice-cancellation')
    await administrative.getByRole('button', { name: 'Dismiss' }).click()
    await main.getByRole('button', { name: 'Delete invoice' }).click()
    await page.getByRole('dialog', { name: 'Delete invoice' }).waitFor()
    await posScreenshot('invoice-deletion')
    await page.getByRole('dialog', { name: 'Delete invoice' }).getByRole('button', { name: 'Dismiss' }).click()
    assert.equal(await receipt.isVisible(), true)
    await main.getByRole('link', { name: 'Invoices', exact: true }).click()
    await main.getByRole('link', { name: /#1/ }).waitFor()
    await page.getByRole('button', { name: 'Language: العربية' }).click()
    await page.getByRole('button', { name: 'الوضع الفاتح' }).click()
    await page.goto(origin + '/#/')
    await main.getByRole('heading', {name: 'صافي الربح التقديري'}).waitFor()
    await posScreenshot('dashboard-ar-cream')
    await page.getByRole('button', {name: 'اللغة: English'}).click()
    await page.getByRole('button', {name: 'Dark mode'}).click()
    await main.getByRole('heading', {name: 'Estimated net profit'}).waitFor()
    await posScreenshot('dashboard-en-espresso')
    await page.getByRole('button', {name:'Search the app',exact:true}).click()
    const globalSearch = page.getByRole('dialog', {name:'Search the app'})
    await globalSearch.getByRole('searchbox').fill('١')
    await globalSearch.getByRole('button', {name:'Search the app',exact:true}).click()
    await globalSearch.getByRole('link', {name:/#1/}).click()
    await page.waitForURL('**/#/invoices?number=1')
    await page.goto(origin + '/#/purchases')
    await main.getByRole('button', {name:'Add purchase'}).click()
    await page.getByRole('dialog', {name:'Add purchase'}).getByRole('combobox', {name:'Inventory item'}).waitFor()
    await posScreenshot('purchase-form')
    await page.goto(origin + '/#/expenses')
    await main.getByRole('button', {name:'Add expense'}).click()
    await page.getByRole('dialog', {name:'Add expense'}).getByLabel('Description').waitFor()
    await posScreenshot('expense-form')
    await page.goto(origin + '/#/reports')
    await main.getByRole('button', {name:'Profit summary'}).click()
    await main.getByRole('heading', {name:'Estimated net profit'}).waitFor()
    await posScreenshot('financial-report')
    await page.goto(origin + '/#/products')
    await main.getByRole('button', {name:'Ingredients and consumables'}).first().click()
    await page.getByRole('dialog', {name:'Ingredients and consumables'}).getByRole('button', {name:'Add ingredient'}).waitFor()
    await posScreenshot('ingredient-editor')
    await page.keyboard.press('Escape')
    await main.getByRole('button', {name:'Add product',exact:true}).click()
    const productForm = page.getByRole('dialog', {name:'Add product'})
    await productForm.getByLabel('Product type').selectOption('weight')
    await posScreenshot('product-create-stock-source')
    await productForm.getByLabel('Stock source').selectOption('existing')
    await productForm.getByRole('combobox').filter({has:page.locator('option[value="beans-stock"]')}).selectOption('beans-stock')
    await productForm.getByText(/1750/).waitFor()
    await posScreenshot('product-link-existing-inventory')
    await page.keyboard.press('Escape')
    await main.getByRole('button', {name:'Delete item'}).first().click()
    await page.getByRole('dialog', {name:'Delete item'}).waitFor()
    await posScreenshot('owner-delete-product')
    await page.goto(origin + '/#/catalog-archive')
    await main.getByRole('button', {name:'Restore',exact:true}).waitFor()
    await posScreenshot('owner-restore-product')
    await page.goto(origin + '/#/monthly')
    await main.getByText('Synthetic consumption', {exact:false}).waitFor()
    await posScreenshot('monthly-account-statement')
    await page.goto(origin + '/#/')
    await page.getByRole('button', {name:'Language: العربية'}).click()
    await page.getByRole('button', {name:'الوضع الفاتح'}).click()
    await page.goto(origin + '/#/beans')
    await main.getByRole('heading', { name: 'البن', exact: true }).waitFor()
    await main.getByRole('heading', { name: 'بن التجربة' }).waitFor()
    await posScreenshot('beans-catalog')
    await main.getByRole('link', { name: 'حركات المخزون' }).click()
    await main.getByText(/رصيد افتتاحي/).waitFor()
    await posScreenshot('stock-movements')
    await page.goto(origin + '/#/products')
    await main.getByRole('heading', { name: 'بن التجربة' }).waitFor()
    await posScreenshot('product-management')
    await page.goto(origin + '/#/settings')
    await main.getByRole('button', { name: 'تحميل البيانات التجريبية' }).click()
    const demoDialog = page.getByRole('dialog', { name: 'إدارة البيانات التجريبية' })
    await demoDialog.waitFor()
    await posScreenshot('demo-management')
    await demoDialog.getByRole('button', { name: 'إغلاق' }).click()
    if (width === 1440) {
      await page.goto(origin + '/#/settings')
      await page.getByRole('button', { name: 'مستخدم جديد' }).click()
      const form = page.locator('form[novalidate]')
      const username = form.locator('input[dir=ltr]')
      const password = form.locator('input[type=password]')
      const save = form.getByRole('button', { name: 'حفظ' })
      await form.locator('input').first().fill('Synthetic staff')
      await username.fill('غير صالح')
      await save.click()
      assert.equal(await form.getByRole('alert').count(), 3)
      assert.equal(await username.evaluate((input) => document.activeElement === input), true)
      await password.fill('short')
      await form.locator('fieldset input').check()
      await username.fill('TESTER')
      await save.click()
      assert.match(await form.getByRole('alert').textContent(), /مستخدم بالفعل/)
      await username.fill('taken')
      await save.click()
      await form.getByRole('alert').waitFor()
      assert.equal(await password.inputValue(), 'short')
      await username.fill('Staff._-')
      await save.click()
      await form.waitFor({ state: 'hidden' })

      for (const state of ['locked', 'setup']) {
        await page.goto(origin + '/?auth=' + state)
        await main.locator('form').first().waitFor()
        await page.evaluate(() => document.fonts.ready.then(() => true))
        const card = await main.locator(':scope > section').boundingBox()
        assert.ok(card.width <= 512 && card.width >= 320)
        assert.ok(Math.abs(card.x + card.width / 2 - width / 2) < 2)
        assert.ok(Math.abs(card.y + card.height / 2 - 400) < 2, state + JSON.stringify(card))
        if (state === 'locked') {
          await main.locator('[name=username]').fill('tester')
          await main.locator('[name=password]').fill('synthetic-incorrect')
          await main.getByRole('button', { name: 'تسجيل الدخول' }).click()
          await main.getByText('بيانات الدخول غير صحيحة.').waitFor()
        }
      }
    }
    if (width === 390) {
      // Keep the simulated top and bottom insets active as a soft keyboard would reduce the viewport.
      await page.setViewportSize({ width, height: 340 })
      await page.goto(origin + '/?auth=setup')
      await main.locator('summary').click()
      const restore = page.getByRole('button', { name: 'اختيار نسخة للاستعادة' })
      await restore.scrollIntoViewIfNeeded()
      assert.ok(await page.evaluate(() => globalThis.scrollY > 0))
      assert.ok((await restore.boundingBox()).y >= 32)
    }
    assert.deepEqual(failures, [])
    await context.close()
    process.stdout.write(`Passed offline browser smoke at ${width}px\n`)
  }
} finally {
  await browser.close()
}
