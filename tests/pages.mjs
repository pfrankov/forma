// Exercise the shipped site below a path prefix. The play button drives the
// production processor in memory. No test may open an audio output device.
import { chromium, webkit } from 'playwright'
import { createServer } from 'node:http'
import { readFileSync } from 'node:fs'
import { once } from 'node:events'
import { extname } from 'node:path'
import assert from 'node:assert/strict'

async function localSite() {
  const mime = {
    '.js': 'text/javascript',
    '.css': 'text/css',
    '.html': 'text/html',
    '.svg': 'image/svg+xml',
    '.woff2': 'font/woff2',
    '.wasm': 'application/wasm',
    '.txt': 'text/plain',
  }
  const server = createServer((request, response) => {
    const match = /^\/forma\/([\w.-]*)(?:\?|$)/.exec(request.url)
    const name = match && (match[1] || 'index.html')
    const type = name && mime[extname(name)]
    if (!type) return response.writeHead(404).end()
    try {
      const data = readFileSync(new URL('../target/pages/' + name, import.meta.url))
      const reply = () => response.writeHead(200, { 'Content-Type': type }).end(data)
      if (name === 'forma.wasm' && process.env.SLOW_LOAD) setTimeout(reply, 9000)
      else reply()
    } catch {
      response.writeHead(404).end()
    }
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  return server
}

const server = process.argv[2] ? null : await localSite()
const url = server ? 'http://127.0.0.1:' + server.address().port + '/forma/' : process.argv[2]
const mobile = Boolean(process.env.WEBKIT)
const engine = mobile ? webkit : chromium
const pinned = process.env.PULSE_SEED
const debug = mobile && !pinned
const seed = Number(pinned ?? 782357)
assert(Number.isSafeInteger(seed) && seed >= 0 && seed <= 0xffffffff)
const frames = 48000 * 10
let browser
try {
  browser = await engine.launch({
    headless: true,
    executablePath: process.env.BROWSER_BINARY,
  })
  const page = await browser.newPage({
    viewport: { width: mobile ? 390 : 1360, height: 900 },
    reducedMotion: 'reduce',
  })
  const issues = []
  const resources = []
  page.setDefaultTimeout(60000)
  page.on('pageerror', (e) => issues.push(e.message))
  page.on('console', (msg) => {
    if (msg.type() === 'error') issues.push(msg.text())
  })
  page.on('response', (response) => {
    if (response.status() >= 400) issues.push(response.url() + ' ' + response.status())
    if (
      response.url().includes('.wasm?') &&
      response.headers()['content-type'] !== 'application/wasm'
    )
      issues.push('Expected application/wasm')
  })
  await page.route('**/*', (route) => {
    const href = route.request().url()
    if (href.startsWith(url)) {
      if (href.slice(url.length).split('?')[0]) resources.push(href.slice(url.length))
      return route.continue()
    }
    issues.push(href)
    return route.abort()
  })
  await page.addInitScript(
    ({ debug, frames }) => {
      const Worklet = window.AudioWorkletNode
      window.HTMLMediaElement.prototype.play = () => {
        throw Error('Media output disabled')
      }
      window.AudioContext = window.webkitAudioContext = function () {
        const context = (window.testContext = new OfflineAudioContext(2, frames, 48000))
        context.getOutputTimestamp = () => ({
          contextTime: context.currentTime,
          performanceTime: performance.now(),
        })
        context.resume = async () => {}
        context.close = async () => {}
        return context
      }
      window.AudioWorkletNode = function (ctx, name, options) {
        if (!(ctx instanceof OfflineAudioContext)) throw Error('Expected offline context')
        const { seed, params } = options.processorOptions
        window.testSource = [seed, params[0], params[1]]
        return new Worklet(ctx, name, options)
      }
      if (!debug)
        Object.defineProperty(crypto, 'getRandomValues', { value: (a) => a.fill(782357) })
      localStorage.setItem(
        'forma.preferences.2',
        JSON.stringify({ level: 100, adaptive: false, movement: false }),
      )
    },
    { debug, frames },
  )
  const target = new URL(url)
  if (debug) target.search = '?debug=1&seed=782357'
  else if (pinned) target.searchParams.set('seed', pinned)
  target.hash = 'pulse'
  const document = await page.goto(target.href)
  assert.equal(document.status(), 200)
  const revision = await page.locator('meta[name="forma-revision"]').getAttribute('content')
  assert.match(revision, /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/)
  if (process.argv[3]) assert.equal(revision, process.argv[3])
  if (debug) {
    await page.waitForSelector('#inspect-grid [data-mark=actual]')
    await page.click('#inspect-close')
  } else assert(!resources.some((path) => path.startsWith('forma.wasm')))
  assert(await page.evaluate(() => !window.testContext))
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  const result = await page.evaluate(async () => {
    const data = await window.testContext.startRendering()
    const pcm = new Int16Array(2 * data.length)
    for (const c of [0, 1]) {
      const channel = data.getChannelData(c)
      for (let i = 0; i < channel.length; i++) pcm[i * 2 + c] = Math.round(32767 * channel[i])
    }
    const digest = await crypto.subtle.digest('SHA-256', pcm.buffer)
    const hash = Array.from(new Uint8Array(digest), (v) =>
      v.toString(16).padStart(2, '0'),
    ).join('')
    return {
      source: window.testSource,
      frames: data.length,
      channels: data.numberOfChannels,
      hash,
      stereo: pcm.some((v, i) => i % 2 && Math.abs(v - pcm[i - 1]) > 60),
    }
  })
  console.log(engine.name(), url, revision, JSON.stringify(result))
  assert.deepEqual(issues, [])
  assert.deepEqual(result.source, [seed, 2, 126])
  if (pinned) {
    assert.equal(new URL(page.url()).searchParams.has('seed'), false)
    assert.equal(await page.locator('h1').textContent(), 'Пульс')
  }
  assert.equal(result.frames, frames)
  assert.equal(result.channels, 2)
  assert(result.stereo)
  if (process.env.EXPECT_PCM) assert.equal(result.hash, process.env.EXPECT_PCM)
  for (const name of ['app.js', 'style.css', 'forma.wasm'])
    assert(resources.includes(name + '?v=' + revision), name)
  for (const href of resources) assert(href.endsWith('?v=' + revision), href)
} finally {
  await browser?.close()
  server?.close()
}
