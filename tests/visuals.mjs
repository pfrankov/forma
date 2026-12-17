// Use real meter packets with the browser test's device-free transport.
// Inspect pixels in the same frame as the draw, before the back buffer
// is returned to the compositor.
import assert from 'node:assert/strict'
import { offline, profile } from './offline.js'

// A driver can reject a program even when it advertises WebGL 2 and
// floating-point targets. Catch this at startup, before opening audio.
async function checkShaderFailure(page, site) {
  await page.addInitScript(() => {
    if (location.search !== '?reject-shader') return
    const gl = WebGL2RenderingContext.prototype
    const state = window.compiler = { live: 0, linked: 0 }
    for (const kind of ['Shader', 'Program', 'Framebuffer', 'Texture']) {
      const create = gl['create' + kind], drop = gl['delete' + kind]
      gl['create' + kind] = function (...args) {
        state.live++
        return create.apply(this, args)
      }
      gl['delete' + kind] = function (...args) {
        state.live--
        return drop.apply(this, args)
      }
    }
    const read = gl.getProgramParameter
    gl.getProgramParameter = function (program, name) {
      if (name === this.LINK_STATUS && ++state.linked === 3) return false
      return read.call(this, program, name)
    }
  })
  await page.goto(site + '?reject-shader#neon')
  assert.deepEqual(await page.evaluate(() => window.compiler), { live: 0, linked: 3 })
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  assert.equal(await page.evaluate(() => guard.options.watch), false)
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Продолжить"]')
}

// Skip a storage allocation before the first draw at a new size. Exercise
// the real framebuffer checks without putting pressure on the host GPU.
async function checkStorage(page, watch, hideToRecover) {
  const original = page.viewportSize()
  const settle = () => page.evaluate(() => new Promise(resolve =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))))
  await page.evaluate(() => {
    const gl = document.querySelector('.shape canvas').getContext('webgl2')
    const draw = gl.drawArrays.bind(gl)
    const storage = gl.texStorage2D.bind(gl)
    const probe = window.probe = { frames: 0, refused: 0, limit: 1008, targets: 0 }
    gl.drawArrays = (...args) => {
      if (!gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING)) probe.frames++
      draw(...args)
    }
    gl.texStorage2D = (...args) => {
      probe.targets++
      if (args[1] > 1 && args[2] === gl.RGBA16F && args[3] > probe.limit) {
        probe.refused++
        return
      }
      storage(...args)
    }
  })
  const read = () => page.evaluate(() => {
    const canvas = document.querySelector('.shape canvas')
    return { ...probe, width: canvas.width, error: canvas.getContext('webgl2').getError() }
  })
  const hide = hidden => page.evaluate(value => {
    Object.defineProperty(document, 'hidden', { configurable: true, value })
    document.dispatchEvent(new Event('visibilitychange'))
  }, hidden)
  await hide(true)
  const frozen = await read()
  for (const width of [780, 1680]) {
    await page.setViewportSize({ width, height: 960 })
    await settle()
    assert.deepEqual(await read(), frozen)
  }
  await hide(false)
  await settle()
  const reduced = await read()
  assert.equal(reduced.refused, 1)
  assert.equal(reduced.width, 1008)
  assert.equal(reduced.frames, frozen.frames + 1)
  assert.equal(reduced.error, 0)
  assert.equal(await watch(), true)

  await page.evaluate(() => { probe.limit = 0 })
  await page.setViewportSize({ width: 790, height: 610 })
  await settle()
  const stopped = await read()
  assert(stopped.refused > reduced.refused && stopped.refused <= reduced.refused + 3)
  assert.equal(stopped.frames, reduced.frames)
  assert.equal(stopped.error, 0)
  assert.equal(await watch(), false)
  assert.equal(await page.getAttribute('#start', 'aria-label'), 'Пауза')
  await settle()
  assert.deepEqual(await read(), stopped)
  await page.evaluate(() => { probe.limit = 1824 })
  if (hideToRecover) {
    await hide(true)
    await hide(false)
    await settle()
  } else {
    // A transient failure can also clear without a visibility change.
    await page.waitForFunction(() => guard.messages.filter(m => m.type === 'watch').at(-1)?.value === true)
  }
  const restored = await read()
  assert.equal(restored.frames, reduced.frames + 1)
  assert.equal(restored.error, 0)
  assert.equal(await watch(), true)
  assert.equal(await page.evaluate(() => guard.contexts), 1)
  await page.evaluate(() => { delete document.hidden })
  await page.setViewportSize(original)
}

export async function checkVisuals(page, site) {
  await checkShaderFailure(page, site)
  const bridge = []
  const scores = [0, 1, 2, 3].map(mode => {
    const samples = []
    let output = samples
    const engine = offline({ mode, seed: 5691, watch: true,
      report: p => { if (p.type === 'meter') output.push(p) } })
    for (let i = 0; i < 750; i++) engine.run()
    if (mode === 2) {
      output = bridge
      engine.send('params', profile(1))
      for (let i = 0; i < 5250; i++) engine.run()
    }
    return samples
  })
  const tracks = [3858616934, 2634502368, 6146384, 20156590, 26160964].map(seed => {
    const packets = []
    const engine = offline({ mode: 2, seed, watch: true,
      report: p => { if (p.type === 'meter') packets.push(p) } })
    for (let i = 0; i < 3750; i++) engine.run()
    return packets
  })
  await page.goto(site + '?visual-test#pulse')
  await page.waitForSelector('.shape canvas', { state: 'attached' })
  const result = await page.evaluate(async ({ scores, tracks, bridge }) => {
    const packets = scores[2]
    const art = await import('./art.js')
    const canvas = document.querySelector('.shape canvas')
    const gl = canvas.getContext('webgl2')
    if (!gl) throw Error('No WebGL 2 context')
    const pixels = () => {
      const a = new Uint8Array(canvas.width * canvas.height * 4)
      gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, a)
      return a
    }
    const measure = (a, b) => {
      let light = 0, change = 0
      for (let i = 0; i < a.length; i += 16) {
        light += a[i] + a[i + 1] + a[i + 2]
        if (b) change += Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2])
      }
      return [light / a.length, change / light]
    }
    // Test individual one-pixel strands in consecutive 60 Hz frames.
    // Over nine frames, compare the light in each 4x4 pixel area too.
    // Subpixel motion across a pixel boundary preserves that local light.
    const localChange = (a, b) => {
      const stride = Math.ceil(canvas.width / 4)
      const cells = new Int32Array(stride * Math.ceil(canvas.height / 4) * 3)
      let sum = 0, delta = 0
      for (let y = 0; y < canvas.height; y++) {
        for (let x = 0; x < canvas.width; x++) {
          const pixel = (canvas.width * y + x) * 4
          const cell = (stride * (y >> 2) + (x >> 2)) * 3
          for (let c = 0; c < 3; c++) {
            sum += a[pixel + c]
            cells[cell + c] += a[pixel + c] - b[pixel + c]
          }
        }
      }
      for (const value of cells) delta += Math.abs(value)
      return delta / sum
    }
    const states = [0, 1, 2, 3].map(mode => {
      art.draw(mode, false)
      return pixels()
    })
    const modes = states.map((a, i) => measure(a, states[(i + 1) % 4]))
    let now = 0
    const clock = () => now
    const raf = window.requestAnimationFrame
    const cancel = window.cancelAnimationFrame
    let scheduled
    window.requestAnimationFrame = callback => { scheduled = callback; return 9 }
    window.cancelAnimationFrame = () => { scheduled = null }
    function tick(stamp) {
      const callback = scheduled
      scheduled = null
      callback(stamp)
    }
    function frame(stamp) {
      tick(stamp)
      return pixels()
    }
    art.draw(2, false)
    art.animate(true, clock, false)
    for (const p of packets) art.respond(p)
    const stamp = performance.now()
    now = 0.67
    const before = frame(stamp)
    now += 1 / 60
    const adjacent = frame(stamp + 1000 / 60)
    now = 0.82
    const response = frame(stamp + 150)
    const spread = localChange(response, before)
    // The same audio time must produce exactly the same pixels.
    const held = frame(stamp + 300)
    const time = performance.now.bind(performance)
    let cursor = stamp + 300
    performance.now = () => cursor
    function advance(steps, duration = 33) {
      for (let i = 0; i < steps && scheduled; i++) tick(cursor += duration)
    }
    // Request Sleep at two seconds. A stalled output clock must hold
    // the visible geometry, regardless of how many display frames pass.
    now = 2
    const origin = frame(cursor += 16)
    art.draw(1, true)
    advance(3)
    const fixed = measure(pixels(), origin)[1]
    let next = 0
    function feed(until) {
      now = until
      while (next < bridge.length && bridge[next].at < now + 0.018) art.respond(bridge[next++])
    }
    feed(4.048)
    // The new score waits for a downbeat even as the sound changes.
    // Both mappings must already participate in one set of vertices.
    const active = gl.getParameter(gl.CURRENT_PROGRAM)
    const read = name => Array.from(gl.getUniform(active, gl.getUniformLocation(active, name)))
    const passes = []
    const draw = gl.drawArrays, instanced = gl.drawArraysInstanced
    gl.drawArrays = function (...args) {
      const width = gl.getParameter(gl.VIEWPORT)[2]
      if (args[0] === gl.POINTS) passes.push(width === canvas.width ? 'scatter' : 'density')
      else if (!gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING)) passes.push('filter')
      else passes.push(width === 1 ? 'camera' : 'field')
      return draw.apply(this, args)
    }
    gl.drawArraysInstanced = function (...args) {
      passes.push(args[0] === gl.TRIANGLE_STRIP ? 'strands' : 'unexpected')
      return instanced.apply(this, args)
    }
    advance(1)
    gl.drawArrays = draw
    gl.drawArraysInstanced = instanced
    const paths = { 1: read('path[16]'), 2: read('path[32]') }
    const joining = read('scenes')
    const middle = pixels()
    art.animate(false, clock, false, true)
    const stopped = !scheduled
    art.respond(packets[0])
    const ignored = !scheduled
    art.animate(true, clock, false)
    art.respond(bridge[next++])
    const resumed = frame(cursor += 6000)
    feed(15.95)
    const end = frame(cursor += 16)
    const finished = read('scenes')
    art.animate(false, clock, true)
    // The idle preview can progress on its own display clock.
    now = 0.82
    art.draw(2, true)
    advance(6, 52)
    const idleWidth = canvas.width
    advance(112)
    art.animate(true, clock, false)
    for (const p of packets) art.respond(p)
    const delayed = cursor + 10000
    for (let i = 0; i < 6; i++) {
      now += 0.13
      tick(delayed + i * 130)
    }
    const reduced = { idleWidth, width: canvas.width, light: measure(pixels())[0] }
    const program = gl.getParameter(gl.CURRENT_PROGRAM)
    const flow = gl.getUniformLocation(program, 'flow')
    const refresh = []
    for (let i = 0; i < 12; i++) {
      now += 1 / 120
      tick(delayed + 800 + i * 1000 / 120)
      refresh.push(gl.getUniform(program, flow)[0])
    }
    // Once the audible clock catches the last packet, don't keep drawing
    // the same surface. Delivery of the next packet restarts interpolation.
    now = packets.at(-1).at
    cursor = delayed + 920
    tick(cursor)
    let duplicateDraws = 0
    gl.drawArraysInstanced = function (...args) {
      duplicateDraws++
      return instanced.apply(this, args)
    }
    advance(12, 1000 / 120)
    gl.drawArraysInstanced = instanced
    const waiting = !scheduled
    art.respond(bridge[0])
    now = (packets.at(-1).at + bridge[0].at) / 2
    const awakened = !!scheduled
    const heldFlow = gl.getUniform(program, flow)[0]
    advance(1, 16)
    const interpolated = gl.getUniform(program, flow)[0] > heldFlow
    art.animate(false, clock, true)
    // Select a third mode before the first morph finishes. The second
    // selection starts in motion without an extra jump or sudden stop.
    const scene = gl.getUniformLocation(program, 'scenes')
    cursor = delayed + 1200
    art.draw(3, true)
    advance(24)
    const loaded = gl.getUniform(program, scene)
    tick(cursor += 720)
    const start = gl.getUniform(program, scene)
    art.draw(0, true)
    tick(cursor)
    const retarget = gl.getUniform(program, scene)
    tick(cursor += 16)
    const coasting = gl.getUniform(program, scene)
    advance(135)
    const arrived = gl.getUniform(program, scene)
    art.draw(0, true)
    const stayed = !scheduled
    performance.now = time
    const continuous = start[3] > loaded[3] && start[3] - loaded[3] < 0.04 &&
      start.every((v, i) => v === retarget[i]) &&
      coasting[3] > start[3] && coasting[3] - start[3] < 0.025 && arrived[0] === 1
    // Replay the same sound levels and clock. Moving one played pitch
    // must leave a different, small footprint in every material.
    function played(mode, note) {
      art.draw(mode, false)
      art.animate(true, clock, false)
      for (const p of scores[mode]) art.respond({ ...p, tones: p.tones ? note : 0 })
      now = 1.95
      const sample = frame(cursor += 1000)
      art.animate(false, clock, true)
      return sample
    }
    const timbres = [0, 1, 2, 3].map(mode => {
      const a = played(mode, 1), b = played(mode, 128)
      return measure(a, b)[1]
    })
    // Hold the level history, instruments and clock constant. Only the
    // written phrase changes. The last three records are close jazz
    // house openings sharing a harmonic starting point.
    function portrait(base, track) {
      art.draw(2, false)
      art.animate(true, clock, false)
      const { call, answer, rhythmA, rhythmB, chords } = track[0]
      for (const p of base) art.respond({ ...p, call, answer, rhythmA, rhythmB, chords })
      now = 9.95
      const sample = frame(cursor += 1000)
      art.animate(false, clock, true)
      return sample
    }
    const a = portrait(tracks[0], tracks[0])
    const repeat = measure(a, portrait(tracks[0], tracks[0]))[1]
    const jazz = tracks.slice(2).map(track => portrait(tracks[2], track))
    const distinct = [
      localChange(a, portrait(tracks[0], tracks[1])),
      ...jazz.map((sample, i) => localChange(sample, jazz[(i + 1) % jazz.length])),
    ]
    window.requestAnimationFrame = raf
    window.cancelAnimationFrame = cancel
    return { modes, paths, fixed, passes, joining, finished, distinct, repeat, response: measure(adjacent, before), spread,
      hold: measure(held, response),
      middle: measure(middle, held), resume: measure(resumed, middle), end: measure(end, middle),
      duplicateDraws, waiting, awakened, interpolated,
      stopped, ignored, stayed, reduced, timbres, refresh, continuous, error: gl.getError() }
  }, { scores, tracks, bridge })
  const why = JSON.stringify(result)
  assert.equal(result.error, 0, why)
  assert.equal(result.repeat, 0, why)
  assert.equal(result.duplicateDraws, 0, why)
  assert(result.waiting && result.awakened && result.interpolated, why)
  assert(result.distinct.every(change => change > 0.35), why)
  assert.deepEqual(result.paths[1], [0, 0, 0, 0], why)
  assert(result.paths[2].some(x => x !== 0), why)
  assert.equal(result.fixed, 0, why)
  assert.deepEqual(result.passes, ['field', 'camera', 'density', 'scatter', 'strands', 'filter'], why)
  assert(result.joining[1] > 0.4 && result.joining[2] > 0.4, why)
  assert.deepEqual(result.finished, [0, 1, 0, 0], why)
  assert(result.continuous, why)
  assert(result.stayed, why)
  assert(result.refresh.every((t, i, a) => !i || t > a[i - 1]), why)
  assert(result.reduced.idleWidth <= 1080 && result.reduced.width <= 720 && result.reduced.light > 0.01, why)
  for (const [light, difference] of result.modes) assert(light > 0.01 && difference > 0.3, why)
  for (const change of result.timbres) assert(change > 0 && change < 0.18, why)
  assert(result.response[1] > 0 && result.response[1] < 0.15, why)
  assert(result.spread > 0 && result.spread < 0.15, why)
  assert(result.middle[1] > 0.1 && result.end[1] > 0.1, why)
  assert(result.stopped && result.ignored && result.hold[1] === 0 && result.resume[1] < 0.01, why)

  await page.goto(site + '?lifecycle#pulse')
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  assert(await page.evaluate(() => guard.options.watch))
  const watch = () => page.evaluate(() => guard.messages.filter(m => m.type === 'watch').at(-1)?.value)
  for (const hidden of [true, false]) {
    await page.evaluate(value => {
      Object.defineProperty(document, 'hidden', { configurable: true, value })
      document.dispatchEvent(new Event('visibilitychange'))
    }, hidden)
    assert.equal(await watch(), !hidden)
  }
  await page.evaluate(() => { delete document.hidden })
  const context = await page.evaluateHandle(() => document.querySelector('.shape canvas')
    .getContext('webgl2').getExtension('WEBGL_lose_context'))
  if (await context.evaluate(ext => !!ext)) {
    await context.evaluate(ext => ext.loseContext())
    await page.waitForFunction(() => guard.messages.filter(m => m.type === 'watch').at(-1)?.value === false)
    await context.evaluate(ext => ext.restoreContext())
    await page.waitForFunction(() => guard.messages.filter(m => m.type === 'watch').at(-1)?.value === true)
  }
  await context.dispose()
  if (await page.evaluate(() => document.fullscreenEnabled)) {
    await page.click('#fullscreen')
    await page.waitForFunction(() => !!document.fullscreenElement)
    await page.waitForSelector('#player.immersive')
    await page.mouse.move(40, 40)
    await page.waitForSelector('#player:not(.immersive)')
    await page.evaluate(() => document.exitFullscreen())
  }
  await page.click('#clock')
  await page.click('#movement')
  assert.equal(await watch(), false)
  await page.click('#movement')
  assert.equal(await watch(), true)
  await page.keyboard.press('Escape')
  await checkStorage(page, watch, true)
  await page.goto(site + '?foreground#neon')
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Пауза"]')
  await checkStorage(page, watch, false)
  await page.click('#start')
  await page.waitForSelector('#start[aria-label="Продолжить"]')
  assert.equal(await watch(), false)
  await page.evaluate(() => localStorage.clear())
  console.log('WebGL strands, response, clock, pause, hidden tab and motion controls passed')
}
