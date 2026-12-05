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
      const user = { id: 'fixture', username: 'tester', displayName: cashier ? 'موظف التجربة' : 'مالك التجربة' }
      const permissions = cashier ? ['pos.sell', 'tables.manage', 'products.read'] : [
        'pos.sell', 'tables.manage', 'products.read', 'inventory.read', 'purchases.read',
        'expenses.read', 'reports.sales.read', 'settings.manage', 'backup.restore',
      ]
      Object.defineProperty(globalThis, '__TAURI_INTERNALS__', {
        value: {
          invoke: async (command, { request }) => {
            if (command === 'auth_action') {
              if (request.type === 'login') throw 'invalid_credentials'
              return { state, permissions, user }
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
    await page.goto(origin + '/#/unknown')
    await page.waitForURL(origin + '/#/')
    if (screenshots && width !== 320) {
      await page.evaluate(() => document.activeElement?.blur())
      await page.mouse.move(0, 0)
      await page.screenshot({ path: resolve(screenshots, (width === 1440 ? 'desktop' : 'mobile') + '-light.png') })
    }
    await page.getByRole('button', { name: 'الوضع الداكن' }).click()
    await page.reload()
    await main.getByRole('heading', { name: 'الرئيسية' }).waitFor()
    assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark')
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    if (screenshots && width !== 320) {
      await page.evaluate(() => document.fonts.ready.then(() => true))
      await page.evaluate(() => document.activeElement?.blur())
      await page.mouse.move(0, 0)
      await page.screenshot({ path: resolve(screenshots, (width === 1440 ? 'desktop' : 'mobile') + '-dark.png') })
    }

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
