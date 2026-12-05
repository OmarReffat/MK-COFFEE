import assert from 'node:assert/strict'
import { URL } from "node:url"
import { readFile } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'
import process from 'node:process'
import { chromium } from 'playwright-core'

const origin = 'https://mk-coffee.test'
const dist = resolve('dist')
const config = JSON.parse(await readFile('src-tauri/tauri.conf.json', 'utf8'))
const types = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.svg': 'image/svg+xml', '.woff2': 'font/woff2',
}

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
      Object.defineProperty(globalThis, '__TAURI_INTERNALS__', {
        value: {
          invoke: async (command) => {
            if (command !== 'auth_action') throw new Error('Unexpected test command')
            return { state: 'authenticated', permissions: ['inventory.read', 'pos.sell'], user: { id: 'fixture', username: 'tester', displayName: 'Test' } }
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
    const nav = page.getByRole('navigation')
    const menu = page.getByRole('button', { name: 'قائمة التنقل' })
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
      assert.ok((await menu.boundingBox()).y >= 32)
    }

    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    assert.equal(await main.evaluate((element) => element === document.activeElement), true)

    if (width < 768) {
      assert.equal(await nav.isVisible(), false)
      await menu.focus()
      await page.keyboard.press('Enter')
      assert.equal(await nav.locator('[aria-current="page"]').evaluate((element) => element === document.activeElement), true)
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
    assert.deepEqual(failures, [])
    await context.close()
    process.stdout.write(`Passed offline browser smoke at ${width}px\n`)
  }
} finally {
  await browser.close()
}
