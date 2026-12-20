import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { setTimeout as delay } from 'node:timers/promises'
import process from 'node:process'
import { verifyNativeSale, verifyNativeStock } from './native-sale.mjs'

const app = 'com.mkcoffee.pos'
const adb = (...args) => execFileSync('adb', args, { encoding: 'utf8', timeout: 30_000 }).trim()

async function until(read, description) {
  for (let attempt = 0; attempt < 60; attempt++) {
    const result = await read()
    if (result) return result
    await delay(500)
  }
  throw new Error('Timed out waiting for ' + description)
}

assert.ok(process.argv[2], 'Pass the signed debug APK path')
adb('install', process.argv[2])
adb('shell', 'cmd', 'connectivity', 'airplane-mode', 'enable')
adb('shell', 'svc', 'wifi', 'disable')
adb('shell', 'svc', 'data', 'disable')
assert.equal(adb('shell', 'settings', 'get', 'global', 'airplane_mode_on'), '1')
adb('shell', 'am', 'force-stop', app)
assert.match(adb('shell', 'am', 'start', '-W', '-n', `${app}/.MainActivity`), /Status: ok/)
const pid = adb('shell', 'pidof', app)
assert.match(pid, /^\d+$/)
const port = adb('forward', 'tcp:0', `localabstract:webview_devtools_remote_${pid}`)
let socket
function capture(name) {
  const directory = process.env.MK_NATIVE_SCREENSHOT_DIR
  if (!directory) return
  mkdirSync(directory, { recursive: true })
  const png = execFileSync('adb', ['exec-out', 'screencap', '-p'], { maxBuffer: 8 * 1024 * 1024, timeout: 30_000 })
  writeFileSync(join(directory, name + '.png'), png)
}

try {
  const target = await until(async () => {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/list`)
      const pages = await response.json()
      return pages.find((page) => page.type === 'page' && page.url.includes('tauri.localhost'))
    } catch {
      return undefined
    }
  }, 'the packaged Android WebView')

  socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', reject, { once: true })
  })
  const replies = new Map()
  const requests = []
  let sequence = 0
  socket.addEventListener('message', ({ data }) => {
    const message = JSON.parse(data)
    if (message.id) {
      replies.get(message.id)?.(message)
      replies.delete(message.id)
    } else if (message.method === 'Network.requestWillBeSent') {
      requests.push(message.params.request.url)
    }
  })

  function send(method, params = {}) {
    return new Promise((resolve, reject) => {
      const id = ++sequence
      replies.set(id, (message) => {
        if (message.error) reject(new Error(`CDP command failed: ${method}`))
        else resolve(message.result)
      })
      socket.send(JSON.stringify({ id, method, params }))
    })
  }

  async function evaluate(expression) {
    const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
    assert.equal(result.exceptionDetails, undefined)
    return result.result.value
  }

  await send('Network.enable')
  await send('Page.reload', { ignoreCache: true })
  const password = randomUUID()
  async function submit(fields) {
    await evaluate(`(() => {
      for (const [name, value] of Object.entries(${JSON.stringify(fields)})) {
        const input = document.querySelector('input[name="' + name + '"]')
        input.value = value
        input.dispatchEvent(new Event('input', { bubbles: true }))
      }
      document.querySelector('form').requestSubmit()
    })()`)
  }
  await until(() => evaluate("Boolean(document.querySelector('input[name=displayName]'))"), 'first-run owner setup')
  await submit({ displayName: 'Synthetic Owner', username: 'tester', password, confirmation: password })
  await until(() => evaluate("document.querySelector('h1')?.textContent === 'الرئيسية'"), 'the home screen')
  assert.equal(await evaluate("document.documentElement.dir"), 'rtl')
  assert.equal(await evaluate("document.documentElement.scrollWidth === innerWidth"), true)
  const webViewVersion = await evaluate("Number(navigator.userAgent.split('Chrome/')[1]?.split('.')[0])")
  assert.ok(webViewVersion >= 111)
  process.stdout.write(`Android WebView Chromium major ${webViewVersion}\n`)

  async function tap(selector) {
    const { x, y, visible } = await evaluate(`(() => {
      const element = document.querySelector(${JSON.stringify(selector)})
      const box = element.getBoundingClientRect()
      return {
        x: box.x + box.width / 2,
        y: box.y + box.height / 2,
        visible: box.top >= 0 && box.bottom <= innerHeight && box.width >= 44 && box.height >= 44,
      }
    })()`)
    assert.ok(visible, 'Expected a visible, touch-sized navigation control')
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 })
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 })
  }
  await tap('.mobile-dock button[aria-expanded]')
  await until(() => evaluate("Boolean(document.querySelector('#secondary-navigation'))"), 'the More menu')
  await tap('.mobile-dock button[aria-expanded]')
  await until(() => evaluate("!document.querySelector('#secondary-navigation')"), 'the closed More menu')
  await tap('.mobile-primary a[href="#/pos"]')
  await until(() => evaluate("location.hash === '#/pos'"), 'the POS route')
  adb('shell', 'input', 'keyevent', 'KEYCODE_BACK')
  await until(() => evaluate("document.querySelector('h1')?.textContent === 'الرئيسية'"), 'the home screen')
  await tap('.mobile-primary a[href="#/tables"]')
  await until(() => evaluate("document.querySelectorAll('.table-card').length === 8"), 'eight persisted default tables')
  await tap('.table-card:first-of-type .table-card-control')
  await until(() => evaluate("Boolean(document.querySelector('.table-dialog[open]'))"), 'the table actions dialog')
  adb('shell', 'input', 'keyevent', 'KEYCODE_BACK')
  await until(() => evaluate("!document.querySelector('.table-dialog[open]') && location.hash === '#/tables'"), 'Back closing the dialog and keeping the Tables screen')
  await tap('.table-card:first-of-type .table-card-control')
  await evaluate(`[...document.querySelectorAll('.table-dialog button')].find((button) => button.textContent.trim() === 'إخراج من الخدمة').click()`)
  await until(() => evaluate("document.querySelector('.table-card')?.dataset.status === 'outOfService' && !document.querySelector('.table-dialog[open]')"), 'a saved service change')
  await tap('.mobile-primary a[href="#/"]')
  await until(() => evaluate("document.querySelector('h1')?.textContent === 'الرئيسية'"), 'home after Tables')
  await tap('.profile summary')
  await evaluate(`[...document.querySelectorAll('button')].find((button) => button.textContent.trim() === 'قفل التطبيق').click()`)
  await until(() => evaluate("Boolean(document.querySelector('input[name=password]')) && !document.querySelector('input[name=username]')"), 'dedicated lock screen')
  await submit({ password })
  await until(() => evaluate("document.querySelector('h1')?.textContent === 'الرئيسية'"), 'home after login')
  const invoiceNumber = await verifyNativeSale(evaluate)
  const printSpoolerAvailable = adb('shell', 'pm', 'list', 'packages', 'com.android.printspooler').includes('com.android.printspooler')
  if (printSpoolerAvailable) {
    await evaluate(`location.hash = '#/invoices?number=${invoiceNumber}'`)
    await until(() => evaluate("Boolean(document.querySelector('.receipt'))"), 'the native sale receipt')
    capture('android-receipt')
    await evaluate("[...document.querySelectorAll('main button')].find(button => button.textContent.trim() === 'طباعة أو حفظ PDF').click()")
    await until(() => /mResumedActivity.*com\.android\.printspooler|topResumedActivity.*com\.android\.printspooler/.test(adb('shell', 'dumpsys', 'activity', 'activities')), 'the Android system print dialog')
    adb('shell', 'input', 'keyevent', 'KEYCODE_BACK')
    await until(() => /mResumedActivity.*com\.mkcoffee\.pos|topResumedActivity.*com\.mkcoffee\.pos/.test(adb('shell', 'dumpsys', 'activity', 'activities')), 'the receipt after cancelling print')
    assert.equal(await evaluate("Boolean(document.querySelector('.receipt'))"), true)
    process.stdout.write('Android system print dialog launched and cancelled; receipt stayed available\n')
  } else {
    process.stdout.write('Android emulator image has no print spooler; system print UI was not exercised\n')
  }
  await verifyNativeStock(evaluate, password)
  process.stdout.write('Android verified weighted checkout, stock reversal, session gating, and demo isolation\n')
  await send('Page.reload', { ignoreCache: true })
  await until(() => evaluate("Boolean(document.querySelector('.app-layout'))"), 'the authenticated shell after profile changes')
  await evaluate("location.hash = '#/beans'")
  await until(() => evaluate("Boolean(document.querySelector('.catalog-card'))"), 'the native beans catalog')
  capture('android-beans')
  await evaluate("location.hash = '#/inventory'")
  await until(() => evaluate("Boolean(document.querySelector('main .table-grid'))"), 'the native inventory cards')
  capture('android-inventory')
  await evaluate(`(() => {
    const item = [...document.querySelectorAll('main .table-grid li')].find(row => row.textContent.includes('Synthetic bottles'))
    const button = [...item.querySelectorAll('button')].find(button => button.textContent.trim() === 'تسجيل هالك')
    button.scrollIntoView({block:'center'})
    button.click()
  })()`)
  await until(() => evaluate("Boolean(document.querySelector('dialog[open][aria-label=\"تسجيل هالك\"]'))"), 'direct mobile waste dialog')
  assert.equal(await evaluate("document.querySelector('dialog[open] select').value"), 'waste')
  assert.equal(await evaluate("document.querySelector('dialog[open] input[type=number]').max"), '10')
  capture('android-record-waste')
  await evaluate(`(() => {
    const dialog = document.querySelector('dialog[open]')
    for (const [selector, value] of [['input[type=number]', '2'], ['input[maxlength="300"]', 'Synthetic Android waste']]) {
      const input = dialog.querySelector(selector)
      input.value = value
      input.dispatchEvent(new Event('input', {bubbles:true}))
    }
    dialog.querySelector('form').requestSubmit()
  })()`)
  await until(() => evaluate("!document.querySelector('dialog[open]') && document.querySelector('main ol')?.textContent.includes('Synthetic Android waste')"), 'saved waste movement')
  assert.equal(await evaluate(`(async () => {
    const inventory = await window.__TAURI_INTERNALS__.invoke('shop_action', {request:{type:'inventory'}})
    return inventory.items.find(row => row.name === 'Synthetic bottles').physical
  })()`), 8)
  assert.equal(await evaluate("document.documentElement.scrollWidth === innerWidth"), true)
  const demo = await evaluate(`window.__TAURI_INTERNALS__.invoke('demo_action', {load:true,password:${JSON.stringify(password)}})`)
  assert.equal(demo, true)
  await send('Page.reload', { ignoreCache: true })
  async function shot(route, selector, name) {
    await evaluate(`location.hash = ${JSON.stringify('#' + route)}`)
    await until(() => evaluate(`Boolean(document.querySelector(${JSON.stringify(selector)}))`), name)
    assert.equal(await evaluate("document.documentElement.scrollWidth === innerWidth"), true)
    capture(name)
  }
  await shot('/', '.shop-kpi', 'android-demo-dashboard-ar-cream')
  await evaluate(`document.querySelector('.shell-header button[aria-label="اللغة: English"]').click()`)
  await evaluate(`document.querySelector('.shell-header button[aria-label="Dark mode"]').click()`)
  await shot('/', '.shop-kpi', 'android-demo-dashboard-en-espresso')
  await shot('/inventory', 'main .table-grid li', 'android-demo-inventory')
  await shot('/purchases', 'main details', 'android-demo-purchases')
  await shot('/expenses', 'main details', 'android-demo-expenses')
  await shot('/reports', '.shop-kpi', 'android-demo-reports')
  await shot('/products', '.catalog-card', 'android-demo-products')
  await evaluate("[...document.querySelectorAll('.catalog-card button')].find(button=>button.textContent.trim()==='Ingredients and consumables').click()")
  await until(() => evaluate("Boolean(document.querySelector('dialog[open] button.ui-button.w-fit'))"), 'native ingredient editor')
  capture('android-demo-ingredient-editor')
  const origin = await evaluate('location.origin')
  // Tauri uses a local channel fetch for responses too large for direct evaluation.
  const channelFetch = await evaluate("window.__TAURI_INTERNALS__.convertFileSrc('plugin:__TAURI_CHANNEL__|fetch', 'ipc')")
  const allowedRequests = [
    'auth_action', 'table_action', 'catalog_action', 'pos_action', 'print_receipt',
    'stock_action', 'shop_action', 'invoice_admin_action', 'net_sales', 'demo_status', 'demo_action',
  ]
  assert.ok(requests.length > 0, 'Expected WebView resource requests')
  const unexpected = requests.filter(url => {
    if (url.startsWith(origin + '/') || url.startsWith('data:') || url === channelFetch) return false
    const ipc = /^(?:ipc:\/\/localhost|http:\/\/ipc\.localhost)\/([\w]+)(?:[?#]|$)/.exec(url)
    return !ipc || !allowedRequests.includes(ipc[1])
  })
  assert.equal(unexpected.length, 0, 'Expected only local WebView resources and explicitly allowed Tauri IPC calls')
  process.stdout.write('Android debug APK installed and started in airplane mode; hardware Back and local resources verified\n')
} finally {
  socket?.close()
  adb('forward', '--remove', `tcp:${port}`)
}
