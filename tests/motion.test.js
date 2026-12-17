import { test } from 'node:test'
import assert from 'node:assert/strict'
import { offline, profile } from './offline.js'
import { Motion } from '../web/motion.js'
import { Player } from '../web/audio.js'

function run(a, seconds) {
  for (let i = 0; i < seconds * a.rate; i += 128) a.run()
}
function measured(mode, rate = 48000, settings = profile(mode)) {
  const packets = []
  const engine = offline({
    mode,
    rate,
    settings,
    watch: true,
    report: (m) => {
      if (m.type === 'meter') packets.push(m)
    },
  })
  return { engine, packets }
}
test('the pulse moves on actual quarter notes at all rates; metering leaves stereo PCM unchanged', () => {
  for (const rate of [44100, 48000, 96000]) {
    const { engine: a, packets } = measured(2, rate)
    const b = offline({ mode: 2, rate })
    for (let i = 0; i < rate * 5; i += 128) {
      a.run()
      b.run()
      assert.deepEqual(a.left, b.left)
      assert.deepEqual(a.right, b.right)
    }
    const times = packets
      .filter((p, i) => p.kick - (packets[i - 1]?.kick ?? 0) > 0.35)
      .map((p) => p.at)
    const quarter = 60 / profile(2)[1]
    // Startup ramps the first beat. Count every subsequent beat in [0, 5).
    assert.equal(times.length, Math.ceil(5 / quarter) - 1)
    for (const [i, t] of times.entries()) {
      const late = t - (i + 1) * quarter
      assert(late >= -1 / rate && late <= 0.017, JSON.stringify({ rate, t, late }))
    }
    assert(packets.length >= 300 && packets.length <= 360)
    a.send('watch', false)
    const n = packets.length
    run(a, 0.5)
    assert.equal(packets.length, n)
  }
})
test('independent bass, drums and synth taps and no invented kicks in quiet modes', () => {
  for (const [id, channels] of [
    [8, ['bass']],
    [9, ['voice']],
    [6, ['voice', 'pluck']],
    [15, ['kick', 'air']],
    [null, []],
  ]) {
    const p = profile(2)
    for (const i of [8, 15, 9, 6]) if (id !== i) p[i + 2] = 0
    const { engine, packets } = measured(2, 48000, p)
    // The new intro puts a closed hat on the first offbeat.
    // The quarter-note kick must still leave the air channel silent.
    const bar = 240 / p[1]
    run(engine, 3 * bar)
    if (id === 15) {
      const first = packets.find((p) => p.air > 0)?.at
      const pickup = (bar * 2) / 16
      assert(packets.some((p) => p.at < 0.2 && p.kick > 0 && p.air === 0))
      assert(Math.abs(first - pickup) < 0.028, JSON.stringify({ first, pickup }))
    }
    for (const k of ['kick', 'air', 'voice', 'bass', 'pluck']) {
      const peak = Math.max(...packets.map((p) => p[k]))
      if (channels.includes(k)) assert(peak > 0.001, k)
      else assert.equal(peak, 0, k)
    }
  }
  for (const mode of [0, 1, 3]) {
    const { engine, packets } = measured(mode)
    run(engine, 5)
    assert(packets.every((p) => p.kick === 0 && p.air === 0))
    assert(packets.some((p) => p.voice > 0 && p.bass > 0))
  }
})
test('display seeks to audible time, drops old frames and freezes on pause', () => {
  const ring = new Motion()
  const { engine, packets } = measured(2)
  run(engine, 6)
  for (const p of packets) ring.push(p, 2)
  assert.equal(ring.count, 128)
  assert.equal(ring.buffer.length, 128)
  const beat = (10 * 60) / profile(2)[1]
  assert(ring.at(beat + 0.04)[0] > 0.6)
  assert(ring.at(beat - 0.04)[0] < 0.17)
  const offbeat = beat + 30 / profile(2)[1]
  const a = Array.from(ring.at(offbeat - 0.02))
  const b = Array.from(ring.at(offbeat + 0.11))
  assert(a[1] < b[1] && a[5] < b[5])
  ring.clear(b)
  assert.deepEqual(Array.from(ring.at(17)), b)
  const p = new Player()
  p.current = {
    context: {
      currentTime: 100,
      getOutputTimestamp: () => ({ contextTime: 4.5, performanceTime: 4500 }),
    },
  }
  assert.equal(p.outputTime(4510), 4.51)
  p.current.context.currentTime = 4.504
  assert.equal(p.outputTime(4510), 4.504)
})

test('Neon animates a played arpeggio without inventing a drum hit', () => {
  const { engine, packets } = measured(3)
  run(engine, 24)
  const ring = new Motion()
  let peak = 0,
    articulation = 0
  for (const p of packets) {
    assert.equal(p.kick, 0)
    assert.equal(p.air, 0)
    if (p.at < 14.39) assert.equal(p.pluck, 0)
    peak = Math.max(peak, p.pluck)
    ring.push(p, 3)
    const controls = ring.at(p.at)
    assert(controls.every(Number.isFinite))
    if (p.at > 14.39) articulation = Math.max(articulation, controls[7])
  }
  assert(peak > 0.001)
  assert(articulation > 0.32)
})
