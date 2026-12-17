// Interactive tests replace the entire device-facing audio adapter with a
// stateful double. Actual WASM rendering below uses OfflineAudioContext only.
import { chromium, webkit } from 'playwright'
import { checkVisuals } from './visuals.mjs'
import { checkInspector } from './inspector.mjs'
import { readFileSync } from 'node:fs'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import assert from 'node:assert/strict'
import { fileURLToPath } from 'node:url'
const child = spawn(fileURLToPath(new URL('../target/release/forma', import.meta.url)), [
  '--port',
  '0',
  '--parent-pipe',
])
const [line] = await once(child.stdout, 'data')
const site = line.toString().trim()
const screenshot = process.env.SHOTS
const engine = process.env.WEBKIT ? webkit : chromium
const browser = await engine.launch({
  headless: true,
  executablePath: process.env.BROWSER_BINARY || undefined,
})
const page = await browser.newPage({ viewport: { width: 1360, height: 860 } })
const errors = [],
  traffic = []
page.setDefaultTimeout(6000)
page.on('pageerror', (e) => errors.push(e.message))
page.on('request', (r) => traffic.push(r.url()))
await page.addInitScript(() => {
  const mock = { messages: [], contexts: 0 }
  window.guard = mock
  const Worklet = window.AudioWorkletNode
  window.AudioContext = class {
    constructor() {
      this.state = 'suspended'
      mock.contexts++
    }
    audioWorklet = { addModule: async () => {} }
    destination = null
    get currentTime() {
      return guard.clock ?? performance.now() / 1000
    }
    getOutputTimestamp() {
      return { contextTime: this.currentTime, performanceTime: performance.now() }
    }
    async suspend() {
      this.state = 'suspended'
      this.onstatechange?.()
    }
    async resume() {
      this.state = 'running'
      this.onstatechange?.()
    }
    async close() {
      this.state = 'closed'
    }
  }
  window.AudioWorkletNode = class {
    constructor(context, ...args) {
      if (context instanceof OfflineAudioContext) return new Worklet(context, ...args)
      mock.options = args[1].processorOptions
      mock.node = this
      queueMicrotask(() => this.port.onmessage?.({ data: { type: 'ready' } }))
    }
    connect() {}
    disconnect() {}
    port = {
      postMessage: (msg) => {
        mock.messages.push(msg)
        if (msg.type === 'pause')
          queueMicrotask(() =>
            this.port.onmessage({ data: { type: 'paused', time: 2, remaining: 15, bpm: 94 } }),
          )
      },
    }
  }
  window.HTMLMediaElement.prototype.play = () => {
    throw Error('Device playback is disabled')
  }
})
const text = (selector) => page.locator(selector).textContent()
const pressed = async (sel, value) =>
  assert.equal(await page.getAttribute(sel, 'aria-pressed'), String(value))
async function shot(name) {
  if (!screenshot) return
  await page.evaluate(() => document.fonts.ready)
  // Wait for the actual destination, including interrupted transitions.
  await page.waitForFunction(() => {
    const gl = document.querySelector('.shape canvas').getContext('webgl2')
    const program = gl.getParameter(gl.CURRENT_PROGRAM)
    const weights = gl.getUniform(program, gl.getUniformLocation(program, 'scenes'))
    return weights[Number(document.body.dataset.mode)] === 1
  })
  await page.mouse.move(2, 2)
  await page.screenshot({ path: screenshot + '/' + name + '.png', animations: 'disabled' })
}
async function close() {
  await page.keyboard.press('Escape')
}
async function group(name) {
  await page.getByRole('button', { name, exact: true }).click()
}
try {
  for (const [path, code, method] of [
    ['/', 200],
    ['/missing', 404],
    ['/forma.wasm', 200, 'HEAD'],
    ['/', 405, 'PUT'],
  ]) {
    const resp = await fetch(site + path.slice(1), { method })
    assert.equal(resp.status, code)
    if (path.endsWith('wasm')) assert.equal(resp.headers.get('content-type'), 'application/wasm')
  }
  await page.goto(site)
  await page.waitForSelector('.shape canvas', { state: 'attached' })
  await shot('desktop')
  await group('Неон')
  assert.equal(await text('h1'), 'Неон')
  assert(await page.locator('#settings').isHidden())
  assert.equal(await text('#detail'), 'Без ударных')
  await shot('neon')
  await page.click('#library')
  await page.click('#create')
  assert(await page.locator('#sequence').isHidden())
  assert.equal(await page.inputValue('#pace'), '50')
  await close()
  await group('Пульс')
  await shot('pulse')
  await page.click('#library')
  await shot('library')
  await page.click('#create')
  await shot('editor')
  await close()
  await group('Медитация')
  assert.equal(await text('h1'), 'Медитация')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  assert(!traffic.some((u) => u.endsWith('.wasm')))
  const offline = await page.evaluate(async () => {
    const { module, instance } = await WebAssembly.instantiateStreaming(fetch('/forma.wasm'))
    const { params, scenes } = await import('/profile.js')
    const { traceReader, Timeline } = await import('/trace.js')
    const reader = traceReader(instance)
    const result = []
    for (let i = 0; i < scenes.length; i++) {
      const ctx = new OfflineAudioContext(2, 48000 * 5, 48000)
      await ctx.audioWorklet.addModule('/processor.js')
      const started = performance.now()
      const node = new AudioWorkletNode(ctx, 'forma', {
        outputChannelCount: [2],
        numberOfInputs: 0,
        numberOfOutputs: 1,
        processorOptions: {
          module,
          seed: 64,
          params: params(i, scenes[i].default, 0),
          volume: 1,
          seconds: 4,
        },
      })
      const armed = new Promise((resolve, reject) => {
        const timeout = setTimeout(
          () => reject(Error('Node did not become ready before render')),
          2600,
        )
        node.port.onmessage = ({ data }) => {
          if (data.type === 'ready') {
            clearTimeout(timeout)
            resolve()
          }
        }
      })
      node.connect(ctx.destination)
      await armed
      const startMs = performance.now() - started
      // Cover the real transferred buffers in an AudioWorkletGlobalScope.
      const live = new Timeline(reader)
      let packets = 0
      // Offline WebKit can render the whole file before the next queued
      // control message. Wait for the opening score itself, never a timer.
      let confirm
      const subscribed = new Promise((resolve, reject) => {
        const alarm = setTimeout(() => reject(Error('Missing opening trace')), 2600)
        confirm = () => {
          clearTimeout(alarm)
          resolve()
        }
      })
      const ended = new Promise((resolve, reject) => {
        const timeout = setTimeout(() => reject(Error('Inspector stream did not finish')), 6000)
        node.port.onmessage = ({ data }) => {
          if (data.type === 'trace') {
            const s = live.accept(data)
            if (s.mode !== i || (data.at >= 0 && Math.abs(s.elapsed - data.at) > 0.0001))
              reject(Error('Step does not agree with the audio clock'))
            if (data.at < 0) confirm()
            packets++
          }
          if (data.type === 'end') {
            clearTimeout(timeout)
            resolve()
          }
        }
      })
      node.port.postMessage({ type: 'trace', value: true })
      await subscribed
      const audio = await ctx.startRendering()
      await ended
      if (packets < 5 || !live.head.peaks) throw Error('Missing transferred trace or stereo meter')
      const l = audio.getChannelData(0),
        r = audio.getChannelData(1)
      let sum = 0,
        side = 0,
        after = 0,
        peak = 0
      for (let j = 0; j < l.length; j++) {
        sum += l[j] * l[j] + r[j] * r[j]
        side += (l[j] - r[j]) ** 2
        if (j >= 4 * 48000) after += Math.abs(l[j]) + Math.abs(r[j])
        peak = Math.max(peak, Math.abs(l[j]), Math.abs(r[j]))
      }
      result.push({
        sum,
        side,
        after,
        peak,
        packets,
        startMs,
        first: l.findIndex((x) => x !== 0),
        last: l.findLastIndex((x) => x !== 0),
        nonzeroAfter: l.slice(4 * 48000).filter((x) => x !== 0).length,
      })
    }
    return result
  })
  console.log(engine.name(), offline)
  for (const x of offline) assert(x.sum > 1 && x.side > 0.2 && x.after === 0 && x.peak < 0.89)
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.click('#settings')
  await group('Сцена')
  await shot('timbre')
  const halo = page.getByRole('slider', { name: 'Шлейф' })
  assert.equal(await halo.inputValue(), '72')
  await halo.press('ArrowRight')
  assert.equal(await halo.inputValue(), '73')
  await close()
  await page.reload()
  await page.click('#settings')
  await group('Сцена')
  assert.equal(await halo.inputValue(), '73')
  await page.click('#reset')
  assert.equal(await halo.inputValue(), '72')
  await close()
  await page.click('#clock')
  await shot('context')
  assert(await page.isChecked('#nature'))
  assert((await text('#nature-description')).includes('суток'))
  await page.click('#adaptive')
  assert((await text('#nature-description')).includes('Ручей и листва'))
  await page.click('#nature')
  assert.equal(await text('#nature-description'), 'Только музыка.')
  await page.click('#movement')
  await close()
  await page.click('#speaker')
  assert.equal(await page.inputValue('#level'), '0')
  await page.click('#speaker')
  assert.equal(await page.inputValue('#level'), '45')
  await page.click('#duration')
  await page.fill('#minutes', '17')
  await page.click('#custom button')
  assert.equal(await text('#remaining'), '17:00')
  await group('Сон')
  await pressed('[data-scene="1"]', true)
  await page.click('#clock')
  assert(await page.locator('#nature-setting').isHidden())
  await close()
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  assert.deepEqual(
    await page.evaluate(() => [guard.options.seconds, guard.options.params[19]]),
    [1020, 0],
  )
  await group('Медитация')
  await pressed('[data-scene="0"]', true)
  assert.equal(await text('#mood'), 'Плавный переход')
  await page.click('#settings')
  await group('Слои')
  assert.equal(await page.locator('.track').count(), 6)
  assert.equal(await page.getByRole('slider', { name: 'Бас' }).inputValue(), '58')
  assert(await page.getByRole('slider', { name: 'Арфа' }).isVisible())
  await page.click('.solo[data-layer="16"]')
  await pressed('.solo[data-layer="16"]', true)
  assert.equal(await text('#mood'), 'Пример · Духовые')
  const activeMix = await page.evaluate(
    () => guard.messages.filter((x) => x.type === 'params').at(-1).value,
  )
  assert.equal(activeMix[18], 0.64)
  for (const index of [8, 9, 10, 11, 12, 17]) assert.equal(activeMix[index], 0)
  await shot('solo')
  await page.click('.solo[data-layer="6"]')
  await pressed('.solo[data-layer="16"]', false)
  await pressed('.solo[data-layer="6"]', true)
  await page.click('.instrument[data-layer="6"]')
  assert.equal(await text('#sound-title'), 'Гитара')
  await pressed('#one', true)
  await page.click('#direct')
  await pressed('#direct', true)
  assert.equal(
    await page.evaluate(() => guard.messages.filter((x) => x.type === 'dry').at(-1).value),
    true,
  )
  await page.getByRole('slider', { name: 'Щипок' }).press('ArrowRight')
  await page.getByRole('slider', { name: 'Баланс' }).press('End')
  assert.equal(
    await page.evaluate(() => guard.messages.filter((x) => x.type === 'params').at(-1).value[30]),
    0.02,
  )
  assert.equal(
    await page.evaluate(() => guard.messages.filter((x) => x.type === 'params').at(-1).value[34]),
    1,
  )
  assert.equal(
    await page.evaluate(
      () => JSON.parse(localStorage.getItem('forma.preferences.2')).instruments[0][6][0],
    ),
    51,
  )
  await shot('guitar')
  await page.click('#instruments')
  await pressed('.solo[data-layer="6"]', true)
  await page.click('.instrument[data-layer="6"]')
  await page.click('#reset')
  assert.equal(await page.getByRole('slider', { name: 'Щипок' }).inputValue(), '50')
  await pressed('#direct', true)
  await close()
  assert.equal(
    await page.evaluate(() => guard.messages.filter((x) => x.type === 'dry').at(-1).value),
    false,
  )
  const mixedLevels = await page.evaluate(
    () => guard.messages.filter((x) => x.type === 'params').at(-1).value,
  )
  assert.equal(mixedLevels[9], 0.72)
  assert.equal(mixedLevels[18], 0.64)
  assert.equal(
    await page.evaluate(() => guard.messages.filter((x) => x.type === 'solo').at(-1).value),
    null,
  )
  await page.click('#variation')
  assert(await page.evaluate(() => guard.messages.some((x) => x.type === 'vary')))
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Продолжить"]')
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  assert.equal(await page.evaluate(() => guard.contexts), 1)
  await page.evaluate(() =>
    guard.node.port.onmessage({ data: { type: 'end', time: 1020, remaining: 0 } }),
  )
  assert.equal(await text('#remaining'), '')
  await page.reload()
  await page.waitForSelector('body[data-mode="0"]')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  assert.equal(await page.isChecked('#adaptive'), false)
  assert.equal(await page.isChecked('#nature'), false)
  await page.click('#clock')
  await page.click('#nature')
  assert((await text('#nature-description')).includes('Ручей и листва'))
  await close()
  await page.setViewportSize({ width: 390, height: 844 })
  await shot('mobile')
  await group('Сон')
  await page.click('#duration')
  await shot('timer')
  await group('25 мин')
  assert.equal(await text('#remaining'), '25:00')
  await page.click('#duration')
  await page.click('#clear')
  assert.equal(await text('#remaining'), '')
  await page.click('#settings')
  await group('Слои')
  assert.equal(await page.locator('#sliders input').count(), 3)
  assert.equal(await page.getByRole('slider', { name: 'Бас' }).inputValue(), '55')
  await close()
  await group('Медитация')
  await page.setViewportSize({ width: 390, height: 667 })
  await page.click('#settings')
  await group('Слои')
  assert.equal(await page.locator('#sliders input').count(), 6)
  await shot('mix')
  await page.click('.instrument[data-layer="8"]')
  await page.getByRole('slider', { name: 'Расстояние' }).press('Home')
  await shot('bass')
  await page.click('#reset')
  await page.click('#instruments')
  await page.click('.solo[data-layer="8"]')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await page.click('#layer-play')
  await page.waitForSelector('#layer-play[aria-label="Пауза в микшере"]')
  assert.equal(await page.evaluate(() => guard.options.solo), 8)
  await page.click('#layer-play')
  await page.waitForSelector('#layer-play[aria-label="Продолжить в микшере"]')
  await page.evaluate(() =>
    guard.node.port.onmessage({ data: { type: 'end', time: 60, remaining: 0 } }),
  )
  await close()
  for (const [width, height] of [
    [320, 568],
    [375, 667],
    [414, 896],
    [667, 375],
    [568, 320],
    [768, 1024],
    [820, 390],
    [1024, 600],
    [1440, 900],
  ]) {
    await page.setViewportSize({ width, height })
    const box = await page.locator('#start').boundingBox()
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
    assert(
      overflow <= 0 && box.y >= 0 && box.y + box.height <= height,
      JSON.stringify({ width, height, box, overflow }),
    )
    if (width === 667) await shot('landscape')
    await page.click('#settings')
    await group('Сцена')
    await halo.scrollIntoViewIfNeeded()
    const visible = await halo.evaluate((el) => {
      const r = el.getBoundingClientRect()
      return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) === el
    })
    assert(visible, 'missing slider at ' + width + 'x' + height)
    await group('Слои')
    await page.click('.instrument[data-layer="10"]')
    const tail = page.getByRole('slider', { name: 'Баланс' })
    await tail.scrollIntoViewIfNeeded()
    const edit = await tail.evaluate((el) => {
      const rect = el.getBoundingClientRect()
      const panel = el.closest('.panel')
      return (
        document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2) === el &&
        panel.scrollWidth <= panel.clientWidth + 1
      )
    })
    assert(edit, 'missing instrument controls at ' + width + 'x' + height)
    await page.click('#instruments')
    await close()
  }
  // Exercise the export using the browser's real download stream. Clear
  // the origin before importing, so the file is the only possible source.
  await page.reload()
  await page.waitForSelector('.shape canvas', { state: 'attached' })
  await page.goto(site + '#neon')
  await page.waitForSelector('body[data-mode="3"]')
  assert.equal(await text('h1'), 'Неон')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  assert.equal(await page.evaluate(() => guard.options.params[0]), 3)
  assert(await page.locator('#sheet').isHidden())
  for (const time of [6, 14, 25, 49, 80]) {
    await page.evaluate(
      (time) => guard.node.port.onmessage({ data: { type: 'progress', time, group: 45, bpm: 50 } }),
      time,
    )
    assert.equal(await page.locator('#instrument-now').count(), 0)
    assert.equal(await text('#mood'), 'Синтезаторная медитация')
  }
  await page.evaluate(() =>
    guard.node.port.onmessage({ data: { type: 'end', time: 26, remaining: 0 } }),
  )
  await page.reload()
  await page.waitForSelector('body[data-mode="3"]')
  await page.goto(site + '#pulse')
  await page.waitForSelector('body[data-mode="2"]')
  assert.equal(await text('h1'), 'Пульс')
  assert.equal(await page.evaluate(() => location.hash), '')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  assert(await page.locator('#settings').isHidden())
  assert(await page.locator('#sheet').isVisible())
  await page.click('#sheet')
  assert(await page.locator('#score-invite').isVisible())
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await close()
  await page.click('#library')
  await page.click('#create')
  await page.fill('#mode-name', 'Полночь')
  await page.fill('#pace', '124')
  await page.selectOption('#phrase', '64')
  await page.selectOption('#fade', '8')
  await page.click('#styles [value="minimal"]')
  await page.click('#styles [value="house"]')
  assert((await text('#set-duration')).includes('2:04'))
  await page.click('#editor [type="submit"]')
  await page.waitForSelector('#library-panel:not(:popover-open)', { state: 'attached' })
  assert.equal(await text('h1'), 'Полночь')
  await page.click('#library')
  await shot('created')
  const [download] = await Promise.all([page.waitForEvent('download'), page.click('#download')])
  const stream = await download.createReadStream(),
    chunks = []
  for await (const chunk of stream) chunks.push(chunk)
  const content = Buffer.concat(chunks),
    pack = JSON.parse(content.toString())
  assert.deepEqual(pack.set, { bars: 64, blend: 8, tracks: ['dub', 'deep'] })
  assert.equal(pack.name, 'Полночь')
  assert(!('players' in pack || 'sound' in pack))
  assert.equal(download.suggestedFilename(), 'Полночь.forma.json')
  await close()
  await page.evaluate(() => localStorage.clear())
  await checkVisuals(page, site)
  await page.reload()
  await page.waitForSelector('body[data-mode="0"]')
  assert.equal(await text('h1'), 'Медитация')
  await page.click('#library')
  const put = (buffer) =>
    page.setInputFiles('#import-file', {
      name: 'mode.forma.json',
      mimeType: 'application/json',
      buffer,
    })
  for (const bad of [
    Buffer.from('{'),
    Buffer.alloc(16385),
    Buffer.from(JSON.stringify({ ...pack, score: 'work' })),
    Buffer.from(JSON.stringify({ ...pack, score: 'other' })),
  ]) {
    await put(bad)
    await page.waitForSelector('#library-error:not([hidden])')
    assert.equal(await page.locator('.pick').count(), 0)
    assert.equal(await text('h1'), 'Медитация')
    await close()
    await page.click('#library')
  }
  await put(content)
  await page.waitForSelector('body[data-mode="2"]')
  assert.equal(await text('h1'), 'Полночь')
  await page.reload()
  await page.waitForSelector('body[data-mode="2"]')
  assert.equal(await text('h1'), 'Полночь')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  const imported = await page.evaluate(() => guard.options.params)
  assert.deepEqual(imported.slice(55, 61), [64, 8, 2, 9, -2, 15])
  assert.equal(imported[0], 2)
  assert(imported.slice(20, 55).every((x) => x === 0))
  assert.equal(imported[1], Math.round(124 + 2 * imported[19]))
  await page.evaluate(() =>
    guard.node.port.onmessage({
      data: { type: 'progress', time: 61, bpm: 124, track: 49, group: 15 },
    }),
  )
  assert.equal(await text('#mood'), 'Даб-техно → дип-хаус')
  assert(await page.locator('#settings').isHidden())
  await page.click('#sheet')
  await page.waitForFunction(() => guard.messages.some((m) => m.type === 'sheet' && m.value))
  const grid = [0x1111, 0x1010, 0x4444, 0x4000, 0x2822, 0x2244, 0x482, 0x201, 0x400]
  await page.evaluate(
    (rows) =>
      guard.node.port.onmessage({ data: { type: 'sheet', bar: 32, at: -1, step: 5, rows } }),
    grid,
  )
  assert.equal(await text('#bar-number'), 'Такт 32')
  assert.equal(await page.locator('.score-row').count(), 8)
  assert.match(await page.locator('.score-row').last().getAttribute('aria-label'), /Аккорд, шаги 11/)
  assert.equal(await page.locator('.score-row').first().locator('.hit').count(), 4)
  assert.equal(await page.locator('.score-row .open').count(), 1)
  assert.equal(await page.locator('.score-row i').count(), 128)
  await shot('score')
  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 750 })
    await shot('score-' + width)
    assert(
      await page.evaluate(() => {
        const el = document.querySelector('#score-panel')
        return el.scrollWidth <= el.clientWidth
      }),
    )
  }
  await page.setViewportSize({ width: 1360, height: 860 })
  await page.click('#sheet-play')
  await page.waitForSelector('#start[aria-label="Продолжить"]')
  assert.equal(await text('#bar-number'), 'Такт 32')
  await page.click('#sheet-play')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  await close()
  await page.waitForFunction(
    () => guard.messages.filter((m) => m.type === 'sheet').at(-1)?.value === false,
  )
  await page.evaluate(() =>
    guard.node.port.onmessage({ data: { type: 'end', time: 70, remaining: 0 } }),
  )
  await page.click('#library')
  await put(content)
  await page.waitForFunction(() => document.querySelector('h1').textContent === 'Полночь 2')
  await page.click('#library')
  await page.getByRole('button', { name: 'Удалить Полночь', exact: true }).click()
  await page.getByRole('button', { name: 'Подтвердить удаление Полночь', exact: true }).click()
  assert.equal(await text('h1'), 'Полночь 2')
  await page.getByRole('button', { name: 'Удалить Полночь 2', exact: true }).click()
  await page.getByRole('button', { name: 'Подтвердить удаление Полночь 2', exact: true }).click()
  assert.equal(await text('h1'), 'Пульс')
  await close()
  for (const [width, height] of [
    [320, 568],
    [375, 667],
    [390, 844],
    [414, 896],
    [518, 340],
    [568, 320],
    [721, 620],
    [768, 1024],
    [900, 800],
    [930, 730],
    [1091, 960],
    [1360, 860],
  ]) {
    await page.setViewportSize({ width, height })
    await group('Неон')
    if (width === 320 || width === 390 || width === 721) await shot('neon-' + width)
    const check = await page.evaluate(() => {
      const header = document.querySelector('header')
      const right = header.querySelector('.right')
      const modes = header.querySelector('.modes')
      const bounds = modes.getBoundingClientRect()
      return (
        header.scrollWidth <= header.offsetWidth + 10 &&
        (bounds.left >= header.querySelector('.brand').getBoundingClientRect().right - 1 ||
          bounds.top > header.querySelector('.brand').getBoundingClientRect().bottom) &&
        (bounds.right <= right.getBoundingClientRect().left + 1 ||
          bounds.top > right.getBoundingClientRect().bottom) &&
        modes.scrollWidth <= modes.offsetWidth + 1 &&
        bounds.right <= innerWidth &&
        bounds.left >= 0 &&
        right.getBoundingClientRect().right <= innerWidth
      )
    })
    assert(check, 'mode picker ' + width)
    await page.click('#variation')
    assert(await page.locator('#notice').isVisible())
    const clear = await page.evaluate(() => {
      const notification = document.querySelector('#notice').getBoundingClientRect()
      const transport = document.querySelector('.transport').getBoundingClientRect()
      return notification.bottom <= transport.top
    })
    assert(clear, 'status covers playback at ' + width)
    await group('Пульс')
    assert(await page.locator('#notice').isHidden())
    await page.click('#library')
    await page.click('#create')
    const panel = page.locator('#library-panel')
    assert(await panel.evaluate((x) => x.scrollWidth <= x.clientWidth + 1), 'mode editor ' + width)
    if (width === 390 || width === 320) await shot('editor-' + width)
    await page.click('#cancel-mode')
    await close()
  }
  console.log(
    'Mode creation, .forma.json, clean import, edits, reset, persistence and removal passed',
  )
  await group('Медитация')
  assert(await page.locator('#settings').isVisible())
  await page.click('#settings')
  await group('Слои')
  await page.click('.instrument[data-layer="9"]')
  await page.getByRole('slider', { name: 'Окраска' }).press('ArrowRight')
  await close()
  await page.click('#library')
  await page.click('#create')
  assert(await page.locator('#sequence').isHidden())
  await page.fill('#mode-name', 'Ранняя смена')
  await page.click('#editor [type="submit"]')
  await page.click('#settings')
  await page.click('.instrument[data-layer="9"]')
  const tint = page.getByRole('slider', { name: 'Окраска' })
  await tint.press('Home')
  await page.click('#reset')
  assert.equal(await tint.inputValue(), '51')
  await close()
  await group('Медитация')
  await page.evaluate(readFileSync('node_modules/axe-core/axe.min.js', 'utf8'))
  for (const panel of ['', '#settings', '#duration', '#clock', '#library']) {
    if (panel) await page.click(panel)
    if (panel === '#settings') {
      await group('Слои')
      await page.click('.solo[data-layer="9"]')
    }
    // An audit during the first translucent frame measures the fade-in
    // instead of the panel's text and background. Reduced motion has no fade.
    if (panel) await page.locator(':popover-open').evaluate(async element => {
      await Promise.all(element.getAnimations().map(animation => animation.finished))
    })
    const failures = await page.evaluate(async () =>
      (await axe.run()).violations
        .filter((v) => v.impact === 'serious' || v.impact === 'critical')
        .map((v) => [v.id, v.nodes.map((n) => n.html).slice(0, 4)]),
    )
    assert.deepEqual(failures, [], JSON.stringify(failures))
    if (panel) await close()
  }
  await checkInspector(page, site)
  // Three strict reloads with the same source of entropy. Inspector preview
  // is silent, the ready acknowledgement commits only the played preset.
  await page.addInitScript(() => {
    if (!location.search.includes('test-starts')) return
    Object.defineProperty(crypto, 'getRandomValues', { value: (a) => a.fill(782357) })
  })
  await page.evaluate(() => localStorage.removeItem('forma.openings.2'))
  await page.setViewportSize({ width: 1360, height: 860 })
  const startHistory = () => page.evaluate(() => localStorage.getItem('forma.openings.2'))
  let previousStart = null
  for (const pin of [false, false, true]) {
    await page.goto(site + '?debug=1&test-starts' + (pin ? '&seed=291184' : '') + '#pulse')
    await page.waitForFunction(() =>
      /Вариация \d+/.test(document.querySelector('#inspect-seed').textContent),
    )
    assert.equal(await page.evaluate(() => guard.contexts), 0)
    const shown = Number((await text('#inspect-seed')).match(/Вариация (\d+)/)[1])
    assert.equal(await startHistory(), previousStart)
    if (pin) assert.equal(shown, 291184)
    else if (!previousStart) assert.equal(shown, 782357)
    else assert.notEqual(shown, 782357)
    await page.click('#inspect-close')
    await page.click('#start')
    await page.waitForSelector('#start[aria-label="Пауза"]')
    assert.equal(await page.evaluate(() => guard.options.seed), shown)
    const heard = await startHistory()
    if (pin) assert.equal(heard, previousStart)
    else {
      assert.notEqual(heard, previousStart)
      if (previousStart)
        assert.notEqual(JSON.parse(heard)[0] & 15, JSON.parse(previousStart)[0] & 15)
    }
    await page.click('#start')
    await page.waitForSelector('#start[aria-label="Продолжить"]')
    await page.click('#start')
    await page.waitForSelector('#start[aria-label="Пауза"]')
    assert.equal(await page.evaluate(() => guard.contexts), 1)
    assert.equal(await startHistory(), heard)
    previousStart = heard
  }
  console.log('Fresh starts → preview, replay, pin and pause checked')
  // Links in the player guide reproduce the musical inputs to the
  // picture, even without the inspector and with recent openings.
  for (const [mode, score] of ['meditate', 'sleep', 'pulse', 'neon'].entries()) {
    await page.goto(site + '?test-starts&seed=3194661#' + score)
    const history = () => page.evaluate(i => localStorage.getItem('forma.openings.' + i), mode)
    const before = await history()
    await page.click('#start')
    await page.waitForSelector('#start[aria-label="Пауза"]')
    assert.deepEqual(await page.evaluate(() => [guard.options.params[0], guard.options.seed]), [mode, 3194661])
    assert.equal(await history(), before)
    assert.equal(new URL(page.url()).searchParams.has('seed'), false)
  }
  await page.goto(site + '#pulse')
  // Exercise the actual play handler and production graph with a strictly
  // offline destination. The fake clock API never creates a device context.
  await page.reload()
  await page.waitForSelector('.shape canvas', { state: 'attached' })
  await page.evaluate(() => {
    window.AudioContext = function () {
      const offline = (window.renderedContext = new OfflineAudioContext(2, 48000 * 61, 48000))
      offline.getOutputTimestamp = () => ({
        contextTime: offline.currentTime,
        performanceTime: performance.now(),
      })
      offline.resume = async () => {}
      offline.close = async () => {}
      return offline
    }
  })
  await page.click('#duration')
  await page.fill('#minutes', '1')
  await page.click('#custom button')
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  const result = await page.evaluate(async () => {
    const offline = window.renderedContext
    if (!(offline instanceof OfflineAudioContext)) throw Error('Unexpected destination')
    const recording = await offline.startRendering()
    const a = recording.getChannelData(0),
      b = recording.getChannelData(1)
    const power = (start, end) =>
      a.subarray(start * 48000, end * 48000).reduce((v, x) => v + x * x, 0)
    return [power(0, 20), power(59, 60), power(60, 61), b.some((x) => Math.abs(x) > 0.001)]
  })
  assert(result[0] > 1 && result[1] < 0.01 && !result[2] && result[3], JSON.stringify(result))
  await page.waitForSelector('#start[aria-label="Воспроизвести"]')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  console.log('Play → WASM → offline stereo → 60 s fade-out passed', result)

  // A real minute tick changes the mix of habitats in an existing session.
  // Only the clock and the destination are simulated. No second start,
  // no reload and no other branch of the score is requested.
  await page.clock.install({ time: new Date(2026, 11, 18, 9, 59, 2) })
  await page.goto(site + '?clock-test#meditate')
  await page.click('#clock')
  for (const id of ['adaptive', 'nature']) {
    if (!(await page.isChecked('#' + id))) await page.click('#' + id)
  }
  assert.match(await text('#nature-description'), /Птицы у ручья/)
  await close()
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  const start = await page.evaluate(() => [guard.options.seed, guard.options.params.at(-2)])
  assert(Math.abs(start[1] - 59 / 120) < 0.0001)
  for (const [hour, habitat, label] of [
    [10, 0.5, 'Вода и листва'],
    [17, 1.5, 'Вечерние сверчки'],
    [23, 2.5, 'Волны у берега'],
    [0, 3, 'Волны у берега'],
    [5, 3.5, 'Птицы у ручья'],
  ]) {
    await page.clock.setSystemTime(new Date(2026, 11, hour < 10 ? 19 : 18, hour, -1, 2))
    await page.clock.fastForward(60_000)
    const result = await page.evaluate(() => [
      guard.contexts,
      guard.options.seed,
      guard.messages.filter((m) => m.type === 'params').at(-1)?.value.at(-2),
    ])
    assert.deepEqual(result, [1, start[0], habitat])
    assert((await text('#nature-description')).startsWith(label))
  }
  console.log('Clock → continuous landscape changes across midnight, same player and seed')
  assert.deepEqual(errors, [])
  assert(traffic.every((u) => u.startsWith(site)))
  console.log('Passed. All network requests stayed on loopback.')
} finally {
  await browser.close()
  child.stdin.end()
  if (child.exitCode === null) await once(child, 'exit')
}
