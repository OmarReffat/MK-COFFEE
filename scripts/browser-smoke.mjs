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
      const state = parameters.get('auth') ?? 'authenticated'
      const cashier = parameters.get('role') === 'cashier'
      const business = parameters.get('business') === '1'
      const user = { id: 'fixture', username: 'tester', displayName: cashier ? 'موظف التجربة' : 'مالك التجربة' }
      const permissions = cashier ? ['pos.sell', 'tables.manage', 'products.read'] : [
        'pos.sell', 'tables.manage', 'products.read', 'inventory.read', 'purchases.read',
        'expenses.read', 'reports.sales.read', 'settings.manage', 'backup.restore', 'tables.configure',
      ]
      if (business && !cashier) permissions.push('inventory.adjust','products.manage','reports.profit.read')
      const sauce={materialId:'sauce',name:'صوص كراميل',baseUnit:'مللي',portionMicros:20000000,priceMinor:500,autoDeduct:true}
      const drink={variantId:'tea',name:'شاي',unit:'كوب',priceMinor:1000,autoDeduct:false}
      let tables = Array.from({ length: 8 }, (_, index) => ({
        id: String(index + 1), name: 'ترابيزة ' + (index + 1), number: index + 1, active: true,
        outOfService: false, createdAt: '2026-01-01T00:00:00Z', updatedAt: '2026-01-01T00:00:00Z',
      }))
      Object.defineProperty(globalThis, '__TAURI_INTERNALS__', {
        value: {
          invoke: async (command, { request }) => {
            if (command === 'auth_action') {
              if (request.type === 'login') throw 'invalid_credentials'
              return { state, permissions, user }
            }
            if (command === 'business_action') {
              if (business) {
                if(request.type==='inventory') return {kind:'inventory',data:[{id:'sauce',name:sauce.name,discrete:false,stockMicros:100000000,valueMinor:1000,addon:sauce,packs:[{id:'sauce',name:'مللي',parentId:null,parentCount:1,baseFactor:1}]}]}
                if(request.type==='catalog') return {kind:'catalog',data:[drink]}
                if(request.type==='addons') return {kind:'addons',data:[sauce]}
                if(request.type==='waste_records') return {kind:'waste_records',data:[{id:'waste',name:sauce.name,unit:'مللي',quantityMicros:5000000,reason:'تالف',actorName:'مالك التجربة',costMinor:50,time:'2026-01-01T12:00:00Z'}]}
                if(request.type==='checkout'){
                  if(request.expectedTotalMinor!==2000||request.addons?.[0]?.portions!==2) throw Error('Incorrect add-on checkout')
                  return {kind:'invoice',data:{id:'sale',time:'2026-01-01T12:00:00Z',totalMinor:2000,reversalOf:null,reversed:false,items:[{name:drink.name,unit:'كوب',quantityMicros:1000000,totalMinor:1000},{name:sauce.name,isAddon:true,unit:null,quantityMicros:2000000,totalMinor:1000}]}}
                }
              }
              if (['inventory','catalog','product_details','purchases','expenses','addons','waste_records'].includes(request.type)) return {kind:request.type,data:[]}
              if (request.type === 'sales_report') return {kind:'sales_report',data:{salesMinor:0,invoices:[]}}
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
              if (request.username === 'staff._-' && request.roles.includes('owner') && request.password.length >= 12) return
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
    await page.goto(origin + '/?business=1#/inventory')
    await main.getByRole('button',{name:'تعديل إعداد الإضافة'}).click()
    await main.getByRole('checkbox',{name:'يستخدم كإضافة للمشروبات'}).waitFor()
    assert.equal(await main.getByRole('checkbox',{name:'يستخدم كإضافة للمشروبات'}).isChecked(),true)
    assert.equal(await main.getByRole('checkbox',{name:'خصم الإضافة تلقائيًا من المخزون'}).isChecked(),true)
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),width)
    if(screenshots && width!==320) await page.screenshot({path:resolve(screenshots,'inventory-addons-'+width+'.png'),fullPage:true})
    await main.getByRole('button',{name:'إلغاء',exact:true}).click()
    await main.getByRole('searchbox',{name:'بحث في السجلات'}).fill('كراميل')
    assert.equal(await main.getByText('تالف',{exact:true}).count(),1)
    await main.getByRole('searchbox',{name:'بحث في السجلات'}).fill('zzz')
    assert.equal(await main.getByText('تالف',{exact:true}).count(),0)
    await page.goto(origin + '/?business=1#/pos')
    await main.getByRole('button',{name:/شاي/}).click()
    await main.getByRole('button',{name:/صوص كراميل/}).click()
    await main.getByRole('textbox',{name:'عدد الإضافات'}).fill('٢')
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),width)
    if(screenshots && width!==320) await page.screenshot({path:resolve(screenshots,'pos-addons-'+width+'.png'),fullPage:true})
    await main.getByRole('button',{name:'تحصيل نقدي وإغلاق الفاتورة'}).click()
    await main.getByRole('heading',{name:'تم تسجيل الفاتورة'}).waitFor()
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
    await page.getByRole('searchbox',{name:'بحث في السجلات'}).fill('٢')
    assert.equal(await tableGrid.locator('li').count(),1)
    await page.getByRole('searchbox',{name:'بحث في السجلات'}).fill('')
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
      await page.goto(origin + '/#/settings')
      await page.getByRole('button', { name: 'مستخدم جديد' }).click()
      const form = page.locator('form[novalidate]')
      const username = form.locator('input[dir=ltr]')
      const password = form.locator('input[type=password]')
      const save = form.getByRole('button', { name: 'حفظ' })
      await form.locator('input').first().fill('Synthetic staff')
      await username.fill('غير صالح')
      await password.fill('short')
      await save.click()
      assert.equal(await form.getByRole('alert').count(), 3)
      assert.equal(await username.evaluate((input) => document.activeElement === input), true)
      assert.equal(await password.inputValue(), 'short')
      await password.fill('synthetic-password')
      await form.locator('fieldset input').check()
      await username.fill('TESTER')
      await save.click()
      assert.match(await form.getByRole('alert').textContent(), /مستخدم بالفعل/)
      await username.fill('taken')
      await save.click()
      await form.getByRole('alert').waitFor()
      assert.equal(await password.inputValue(), 'synthetic-password')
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
