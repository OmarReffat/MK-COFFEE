import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { setTimeout as delay } from 'node:timers/promises'
import process from 'node:process'

const app = 'com.mkcoffee.pos'
const adb = (...args) => execFileSync('adb', args, { encoding: 'utf8', timeout: 30_000 }).trim()

async function until(read) {
  for (let attempt = 0; attempt < 60; attempt++) {
    const result = await read()
    if (result) return result
    await delay(500)
  }
  throw new Error('Timed out waiting for Android startup or navigation')
}

assert.ok(process.argv[2], 'Pass the signed debug APK path')
adb('install', process.argv[2])
adb('shell', 'cmd', 'connectivity', 'airplane-mode', 'enable')
adb('shell', 'svc', 'wifi', 'disable')
adb('shell', 'svc', 'data', 'disable')
adb('shell', 'am', 'force-stop', app)
assert.match(adb('shell', 'am', 'start', '-W', '-n', `${app}/.MainActivity`), /Status: ok/)
const pid = adb('shell', 'pidof', app)
assert.match(pid, /^\d+$/)
const port = adb('forward', 'tcp:0', `localabstract:webview_devtools_remote_${pid}`)
let socket

try {
  const target = await until(async () => {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/list`)
      const pages = await response.json()
      return pages.find((page) => page.type === 'page' && page.url.includes('tauri.localhost'))
    } catch {
      return undefined
    }
  })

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
    const result = await send('Runtime.evaluate', { expression, returnByValue: true })
    assert.equal(result.exceptionDetails, undefined)
    return result.result.value
  }

  await send('Network.enable')
  await send('Page.reload', { ignoreCache: true })
  await until(() => evaluate("document.querySelector('h1')?.textContent === 'الرئيسية'"))
  assert.equal(await evaluate("document.documentElement.dir"), 'rtl')
  assert.equal(await evaluate("document.documentElement.scrollWidth === innerWidth"), true)
  assert.ok(await evaluate("Number(navigator.userAgent.split('Chrome/')[1]?.split('.')[0]) >= 111"))
  const { x, y } = await evaluate(`(() => {
    const link = document.querySelector('main a[href="#/pos"]')
    const box = link.getBoundingClientRect()
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
  })()`)
  assert.ok(x > 0 && y > 0)
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 })
  await until(() => evaluate("location.hash === '#/pos'"))
  adb('shell', 'input', 'keyevent', 'KEYCODE_BACK')
  await until(() => evaluate("document.querySelector('h1')?.textContent === 'الرئيسية'"))
  const origin = await evaluate('location.origin')
  assert.ok(requests.length > 0, 'Expected WebView resource requests')
  assert.ok(requests.every((url) => url.startsWith(origin + '/') || url.startsWith('data:')))
  process.stdout.write('Android debug APK installed and started in airplane mode; hardware Back and local resources verified\n')
} finally {
  socket?.close()
  adb('forward', '--remove', `tcp:${port}`)
}
