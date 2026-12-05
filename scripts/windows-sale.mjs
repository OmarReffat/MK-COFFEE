import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'
import { verifyNativeSale } from './native-sale.mjs'

const browser = await chromium.connectOverCDP('http://127.0.0.1:9227')
try {
  const page = browser.contexts().flatMap(context => context.pages()).find(page => page.url().includes('tauri.localhost'))
  assert.ok(page, 'Expected the packaged WebView2 page')
  const session = await page.context().newCDPSession(page)
  await verifyNativeSale(async expression => {
    const result = await session.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })
    assert.equal(result.exceptionDetails, undefined)
    return result.result.value
  })
} finally {
  await browser.close()
}
