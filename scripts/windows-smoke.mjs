import assert from 'node:assert/strict'
import { setTimeout as delay } from 'node:timers/promises'
import process from 'node:process'
import { URL } from 'node:url'
import { chromium } from 'playwright-core'

const endpoint = 'http://127.0.0.1:9217'
let browser
for (let attempt = 0; attempt < 30 && !browser; attempt++) {
  try {
    browser = await chromium.connectOverCDP(endpoint, { timeout: 1500 })
  } catch {
    await delay(500)
  }
}
assert.ok(browser, 'The packaged WebView2 debugging endpoint did not start')

try {
  const context = browser.contexts()[0]
  assert.ok(context)
  const page = context.pages()[0] ?? await context.waitForEvent('page')
  await page.getByRole('heading', { name: 'الرئيسية' }).waitFor({ timeout: 15_000 })
  const origin = new URL(page.url()).origin
  assert.match(origin, /^https?:\/\/tauri\.localhost$/)
  const requests = []
  page.on('request', (request) => requests.push(request.url()))
  await page.reload()
  await page.getByRole('navigation').getByRole('link', { name: 'المخزون' }).click()
  await page.getByRole('heading', { name: 'المخزون' }).waitFor()
  await page.goBack()
  await page.getByRole('heading', { name: 'الرئيسية' }).waitFor()
  assert.equal(await page.locator('html').getAttribute('dir'), 'rtl')
  assert.ok(requests.length > 0)
  assert.ok(requests.every((url) => url.startsWith(origin + '/') || url.startsWith('data:')))
  process.stdout.write('Packaged WebView2 startup, reload, navigation, and local requests verified with external proxy traffic blocked\n')
} finally {
  await browser.close()
}
