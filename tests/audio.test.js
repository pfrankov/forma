import test from 'node:test'
import assert from 'node:assert/strict'
import { offline, profile } from './offline.js'
import { scenes, daytime, partOrder, neutral, params } from '../web/profile.js'

function measure(s, seconds) {
  let n = 0,
    l = 0,
    r = 0,
    c = 0,
    peak = 0,
    previous = 0,
    previousRight = 0,
    diff = 0
  for (let k = 0; k < seconds * s.rate; k += 128) {
    const running = s.run()
    for (let i = 0; i < 128; i++) {
      const a = s.left[i],
        b = s.right[i]
      peak = Math.max(peak, Math.abs(a), Math.abs(b))
      if (n) diff = Math.max(diff, Math.abs(a - previous), Math.abs(b - previousRight))
      previousRight = b
      previous = a
      l += a * a
      r += b * b
      c += a * b
      n++
    }
    if (!running) break
  }
  return { peak, rms: Math.sqrt((l + r) / (2 * n)), corr: c / Math.sqrt(l * r), diff }
}
test('profiles map every control to the DSP, local time affects pace', () => {
  for (const i of [0, 1, 2, 3]) {
    assert.equal(scenes[i].default.length, 17)
    const noon = profile(i, 1),
      night = profile(i, -1)
    assert.equal(noon.length, 20 + partOrder.length * neutral.length + 6)
    assert(noon.slice(20, 55).every((x) => x === 0))
    assert.equal(noon.at(-1), [125, 41, 15, 45][i])
    assert.deepEqual(
      noon.slice(55, 59),
      i === 2 ? [48, 16, 4, (1 << 16) | 228] : [0, 0, 0, 0],
    )
    assert.equal(noon[14], scenes[i].default[12] / 100)
    assert.equal(noon[19], 1)
    assert(noon[1] > night[1])
  }
  assert.equal(daytime(new Date(2000, 0, 1, 14)).sky, 1)
  assert.equal(daytime(new Date(2000, 0, 1, 2)).sky, -1)
})
test('same seed repeats in isolation; another seed diverges', () => {
  const a = offline(),
    b = offline(),
    c = offline({ seed: 64 })
  for (let i = 0; i < 640; i++) {
    a.run()
    b.run()
    c.run()
  }
  assert.deepEqual(a.left, b.left)
  assert.deepEqual(a.right, b.right)
  assert.notDeepEqual(a.left, c.left)
  a.send('vary', 772)
  for (let i = 0; i < 1200; i++) {
    a.run()
    b.run()
  }
  assert.notDeepEqual(a.left, b.left)
})
test('four stereo modes at common low and high output rates; memory stays fixed', () => {
  for (const rate of [44100, 48000, 96000])
    for (const mode of [0, 1, 2, 3]) {
      const s = offline({ mode, rate }),
        bytes = s.node.dsp.memory.buffer.byteLength
      const { rms, corr, peak, diff } = measure(s, 9)
      const context = JSON.stringify({ mode, rate, rms, corr, peak, diff })
      assert(rms > 0.005 && rms < 0.2, context)
      assert(corr > -0.55 && corr < 0.93, context)
      assert(peak < 0.85 && diff < 0.065, context)
      assert.equal(bytes, s.node.dsp.memory.buffer.byteLength)
    }
})
test('the first Pulse phrase leaves the rhythm audible without muting the keyboards', () => {
  // Compare the full arrangement to bass and drums at the same clock. This measures the
  // consequence of enabling the upper parts, including bus dynamics.
  // It is not an isolated stem or a perceived-loudness estimate.
  const rhythm = profile(2)
  for (const id of partOrder) if (id !== 8 && id !== 15) rhythm[2 + id] = 0
  const band = offline({ mode: 2 }),
    base = offline({ settings: rhythm })
  let backing = 0,
    difference = 0
  for (let at = 0; at < 48000 * 9; at += 128) {
    band.run()
    base.run()
    for (const ch of ['left', 'right']) {
      for (let i = 0; i < 128; i++) {
        backing += base[ch][i] ** 2
        difference += (band[ch][i] - base[ch][i]) ** 2
      }
    }
  }
  const relative = Math.sqrt(difference / backing)
  // The upper part should stay audible without overpowering the rhythm section.
  assert(relative > 0.045 && relative < 0.2, String(relative))
})
test('the exposed hand drum stays behind the downbeat even after a keyboard rest', () => {
  const settings = profile(2)
  for (const id of partOrder) if (id !== 15) settings[2 + id] = 0
  const kit = offline({ mode: 2, settings, seed: 782357 })
  // The first kick is still inside the startup fade. Use the next downbeat.
  // In bars 1, 3 and 9 the drum answers on step 12. In bar 5 the
  // inside voice joins the bass on step 11. The hand moves to step 8
  // and leaves the following part of the chord free of a second attack.
  const windows = [240 / 126, 4.66, 16.08, 8.94, 1.32, 5.13, 8.46, 16.56].map((time) => ({
    start: Math.round(time * kit.rate),
    sum: 0,
  }))
  const length = Math.round(0.055 * kit.rate)
  for (let at = 0; at < windows.at(-1).start + length; at += 128) {
    kit.run()
    for (const w of windows) {
      const end = Math.min(128, w.start + length - at)
      for (let i = Math.max(0, w.start - at); i < end; i++)
        w.sum += kit.left[i] ** 2 + kit.right[i] ** 2
    }
  }
  const [kick, gap, secondGap, afterChord, ...taps] = windows.map((w) => Math.sqrt(w.sum / (2 * length)))
  assert(kick > 0.05)
  assert([gap, secondGap, afterChord].every((x) => x < 0.07 * kick),
    JSON.stringify({ kick, gap, secondGap, afterChord }))
  for (const rms of taps) assert(rms > 0.07 * kick && rms < 0.25 * kick, JSON.stringify({ kick, taps }))
})
test('no noise floor when all instrument layers are off', () => {
  const settings = profile(0)
  settings.fill(0, 8, 13)
  settings.fill(0, 17, 19)
  const s = offline({ settings })
  assert.equal(measure(s, 6).peak, 0)
})
test('fade, pause, timer, resume and exact end at a non-quantum boundary', () => {
  const s = offline({ seconds: 3.123, rate: 44100 })
  measure(s, 1)
  s.send('pause')
  measure(s, 0.22)
  assert.equal(s.node.last.type, 'paused')
  const hold = s.node.remaining
  assert.equal(measure(s, 0.5).peak, 0)
  assert.equal(s.node.remaining, hold)
  s.send('play')
  assert(measure(s, 3).peak > 0.01)
  assert.equal(s.node.last.type, 'end')
  assert.equal(s.node.elapsed, Math.round(3.123 * 44100))
  assert.equal(Math.abs(s.left.at(-1)), 0)
})
test('volume changes, timer cancellation during fade and unusual render block sizes', () => {
  const s = offline({ seconds: 3 })
  measure(s, 2.95)
  const previous = s.left[127]
  s.send('timer', 0)
  s.run()
  assert(Math.abs(previous - s.left[0]) < 0.001)
  assert(measure(s, 1).rms > 0.004)
  s.send('volume', 0)
  measure(s, 0.6)
  assert(measure(s, 1).peak < 1e-7)
  s.send('volume', 1)
  for (const n of [13, 64, 256, 517]) {
    const channels = [new Float32Array(n), new Float32Array(n)]
    s.node.process([], [channels])
    for (const c of channels) {
      assert(c.every(Number.isFinite))
      assert(c.some((x) => x !== 0))
    }
  }
})
test('direct exit from Pulse sustains the transition and never jumps in tempo', () => {
  for (const to of [0, 1]) {
    const s = offline({ mode: 2 })
    measure(s, 14)
    const initial = measure(s, 2).rms
    const tempo = s.node.dsp.tempo()
    s.send('params', profile(to))
    s.run()
    assert(Math.abs(s.node.dsp.tempo() - tempo) < 0.2)
    measure(s, 1)
    const middle = measure(s, 4).rms
    measure(s, 9)
    const after = measure(s, 5).rms
    const dip = 20 * Math.log10(middle / Math.sqrt(initial * after))
    assert(dip > -5 && dip < 5, 'dip ' + dip)
    assert(Math.abs(s.node.dsp.tempo() - profile(to)[1]) < 2)
  }
})
test('layer extremes and repeated reversals never poison the mix', () => {
  const s = offline({ seed: 431 })
  for (let i = 0; i < 18; i++) {
    const values = profile(i % 3)
    values.fill(i % 2, 2, 19)
    s.send('params', values)
    s.send('vary', i * 279)
    const { peak } = measure(s, 1)
    assert(peak < 0.89)
  }
})
test('the six independent solo layers sound promptly, respect mute and restore the mix', () => {
  const ids = [6, 7, 8, 9, 10, 16]
  const settings = profile(0)
  for (const id of ids) {
    const solo = profile(0)
    for (const candidate of ids) if (candidate !== id) solo[candidate + 2] = 0
    const a = offline({ settings: solo })
    a.send('solo', id)
    const event = measure(a, 1.6)
    assert(event.rms > 0.00035 && event.peak < 0.84, JSON.stringify({ id, event }))
    assert.equal(a.node.dsp.solo_mask(), 1 << partOrder.indexOf(id))
    a.send('solo', null)
    a.send('params', settings)
    assert(measure(a, 2).rms > 0.004)
  }
})
test('a wind solo can take the melody during a rest without stopping the clock', () => {
  const a = offline({ mode: 0 })
  const settings = profile(0)
  for (const id of [6, 7, 8, 9, 10, 15]) settings[id + 2] = 0
  a.send('params', settings)
  measure(a, 3)
  const now = a.node.elapsed
  a.send('solo', 16)
  assert(measure(a, 2).rms > 0.00035)
  assert.equal(a.node.elapsed - now, 2 * a.rate)
})
test('first quantum survives small callbacks and a timer shorter than a quantum', () => {
  const full = offline(),
    split = offline()
  full.run()
  let off = 0
  for (const n of [1, 9, 41, 11, 66]) {
    const output = [new Float32Array(n), new Float32Array(n)]
    split.node.process([], [output])
    for (const [j, original] of [full.left, full.right].entries()) {
      assert.deepEqual(output[j], original.slice(off, off + n))
    }
    off += n
  }
  full.run()
  split.run()
  assert.deepEqual(full.left, split.left)
  const tiny = offline({ seconds: 59 / 48000 })
  assert.equal(tiny.run(), false)
  assert.equal(tiny.node.elapsed, 59)
  assert(tiny.left.slice(58).every((x) => x === 0))
})
test('direct monitor and room use one clock, comparison fades continuously', () => {
  const a = offline(),
    b = offline()
  for (let j = 0; j < 1400; j++) {
    if ([130, 300, 412, 846, 900, 1011].includes(j))
      a.send('dry', [130, 412, 900].includes(j))
    const previous = a.left.at(-1)
    a.run()
    b.run()
    assert.equal(a.node.dsp.group(), b.node.dsp.group())
    assert.equal(a.node.dsp.score_step(), b.node.dsp.score_step())
    assert.equal(a.node.elapsed, b.node.elapsed)
    assert(Math.abs(previous - a.left[0]) < 0.06)
    if (j === 50 || j >= 1044) {
      assert.deepEqual(a.left, b.left)
      assert.deepEqual(a.right, b.right)
    }
    if (j === 280) assert.notDeepEqual(a.right, b.right)
  }
})
test('an edit of one muted instrument cannot colour an exposed bass', () => {
  const adjust = { 6: [5, 100, 0, 0, 100] }
  const a = offline({ solo: 8, settings: params(0, scenes[0].default, 0, 8) })
  const b = offline({ solo: 8, settings: params(0, scenes[0].default, 0, 8, adjust) })
  for (let j = 0; j < 1050; j++) {
    a.run()
    b.run()
    assert.deepEqual(a.left, b.left)
    assert.deepEqual(a.right, b.right)
  }
})
test('direct comparison isolates the original stereo pair from all room and seating controls', () => {
  const base = params(0, scenes[0].default, 0, 6)
  const other = params(0, scenes[0].default, 0, 6, { 6: [50, 50, 50, 96, 8] })
  other[4] = 0
  other[13] = 0
  other[14] = 0
  other[15] = 0
  const a = offline({ settings: base, solo: 6, dry: true })
  const b = offline({ settings: other, solo: 6, dry: true })
  const c = offline({ settings: other, solo: 6, dry: false })
  let heard = 0
  for (let j = 0; j < 1800; j++) {
    a.run()
    b.run()
    c.run()
    assert.deepEqual(a.left, b.left)
    assert.deepEqual(a.right, b.right)
    for (let k = 0; k < 128; k++) heard += Math.abs(a.left[k] - c.left[k])
  }
  assert(heard > 1)
})
test('bass sustains the two quiet scenes', () => {
  for (const mode of [0, 1]) {
    const s = offline({ mode, solo: 8, settings: params(mode, scenes[mode].default, 0, 8) })
    measure(s, 0.8)
    let silences = 0
    for (let n = 0; n < 36; n++) {
      const stats = measure(s, 0.25)
      assert(stats.peak < 0.7)
      if (stats.rms < 0.00045) silences++
    }
    assert(silences <= 2, 'bass gaps ' + mode + ' ' + silences)
  }
})
test('every exposed instrument responds to the performer and the stereo balance', () => {
  for (const id of partOrder.filter((i) => scenes[0].instruments[i])) {
    const create = (knobs) =>
      offline({ solo: id, settings: params(0, scenes[0].default, 0, id, { [id]: knobs }) })
    const soft = create([8, 15, 20, 15, 8]),
      hard = create([91, 88, 80, 15, 92])
    const drySoft = create([8, 15, 20, 15, 50]),
      dryHard = create([91, 88, 80, 15, 50])
    drySoft.send('dry', true)
    dryHard.send('dry', true)
    let l = 0,
      r = 0,
      l2 = 0,
      r2 = 0,
      delta = 0
    for (let k = 0; k < 860; k++) {
      soft.run()
      hard.run()
      drySoft.run()
      dryHard.run()
      for (let j = 0; j < 128; j++) {
        l += soft.left[j] ** 2
        r += soft.right[j] ** 2
        l2 += hard.left[j] ** 2
        r2 += hard.right[j] ** 2
        if (k > 40) delta += Math.abs(drySoft.left[j] - dryHard.left[j])
      }
    }
    assert(l > r && r2 > l2 && delta > 0.5, JSON.stringify({ id, l, r, l2, r2, delta }))
  }
})

test('Neon stems stay separate, with an empty drum track and no residual signal', () => {
  for (const layer of [6, 8, 9, 10, 15]) {
    const settings = params(3, scenes[3].default, 0, layer)
    const s = offline({ settings, mode: 3 })
    const level = measure(s, layer === 6 ? 24 : 12)
    if (layer === 15) assert.equal(level.peak, 0)
    else assert(level.rms > 0.0004 && level.peak < 0.8, JSON.stringify({ layer, level }))
  }
})

test('quick scene changes do not revive a discarded solo or silence the final mode', () => {
  const s = offline({ mode: 3 })
  measure(s, 9)
  for (const mode of [0, 2, 0, 3, 1, 2, 3]) {
    s.send('params', profile(mode))
    s.send('vary', mode * 369 + 49)
    const frame = measure(s, 0.83)
    assert(Number.isFinite(frame.rms) && frame.diff < 0.15)
  }
  const band = measure(s, 23)
  assert(Number.isFinite(band.rms) && band.rms > 0.004 && band.peak < 0.8)
  assert.equal(s.node.dsp.solo_mask(), 0)
  assert.equal(s.node.dsp.group(), 45)
})
