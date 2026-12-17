import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { atHour, daytime, params, scenes } from '../web/profile.js'
import { Timeline, traceReader } from '../web/trace.js'
import { offline, profile } from './offline.js'

test('local hours select habitats independently of date and brightness', () => {
  for (const [hour, habitat] of [
    [0, 3],
    [4, 3],
    [5, 3.5],
    [6, 0],
    [7, 0],
    [10, 0.5],
    [12, 1],
    [17, 1.5],
    [20, 2],
    [23, 2.5],
  ]) {
    const a = daytime(new Date(2001, 1, 16, hour))
    assert.deepEqual(a, daytime(new Date(2027, 6, 6, hour)))
    assert.equal(a.habitat, habitat)
  }
  assert.equal(atHour(7).sky, atHour(21).sky)
  assert.notEqual(atHour(7).habitat, atHour(21).habitat)
  for (let m = 0; m < 1440; m++) {
    const a = atHour(m / 60),
      b = atHour(((m + 1) % 1440) / 60)
    const delta = Math.abs(a.habitat - b.habitat)
    assert(Math.min(delta, 4 - delta) < 0.009)
  }
  assert.equal(profile(0).at(-2), -1)
  assert.equal(params(0, scenes[0].default, 0, 9).at(-2), -2)
  for (const mode of [1, 2, 3]) assert.equal(profile(mode, 0, 1).at(-2), -2)
})

const reader = traceReader(
  await WebAssembly.instantiate(
    new WebAssembly.Module(
      readFileSync(
        new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
      ),
    ),
  ),
)
function live(habitat, sky = 0) {
  const tape = new Timeline(reader),
    notes = [],
    scenes = []
  const stream = offline({
    settings: profile(0, sky, habitat),
    report(packet) {
      if (packet.type !== 'trace') return
      const s = tape.accept(packet)
      // A control revision reissues a forecast on the last played step.
      if (packet.revision) return
      notes.push([s.bar, s.step, s.notes, s.choices, s.motifLine])
      scenes.push([s.habitat, s.wildlife, s.air_level])
      const next = tape.bars.get(s.bar)[s.step + 1]
      if (next) assert.equal(next.habitat, 0)
    },
  })
  stream.send('trace', true)
  return { ...stream, notes, scenes }
}

test('stereo sound changes at a fixed tempo, notes and choices stay identical', () => {
  const runs = [-2, -1, 0, 1, 2, 3].map((h) => live(h))
  const [dry, ...wet] = runs
  const sum = wet.map(() => [0, 0, 0, 0, 0])
  for (let k = 0; k < 375 * 16; k++) {
    for (const s of runs) s.run()
    for (const [i, s] of wet.entries()) {
      const total = sum[i]
      for (let n = 0; n < s.left.length; n++) {
        const a = s.left[n] - dry.left[n],
          b = s.right[n] - dry.right[n]
        total[0] += a * a
        total[1] += b * b
        total[2] += (a - b) ** 2
        total[3] += dry.left[n] ** 2 + dry.right[n] ** 2
        total[4] += (s.left[n] - wet[(i + 1) % wet.length].left[n]) ** 2
      }
    }
  }
  assert(dry.scenes.every((s) => s[0] === 0 && s[2] === 0))
  for (const [i, s] of wet.entries()) {
    const [a, b, side, score, diff] = sum[i]
    assert(a > 0.001 && b > 0.001 && side > 0.001 && diff > 0.001)
    assert(a + b < score * 0.04)
    assert.deepEqual(s.notes, dry.notes)
    assert(s.scenes.slice(1).every(([h]) => h === [5, 1, 2, 3, 4][i]))
  }
})

test('clock and landscape switches slew, then remove all field input', () => {
  const sound = live(0)
  const dry = live(-2)
  let prev = 0,
    largest = 0,
    late = 0
  for (let k = 0; k < 375 * 17; k++) {
    if (k === 1250) sound.send('params', profile(0, 0, 3))
    if (k === 2300) sound.send('params', profile(0, 0, -2))
    sound.run()
    dry.run()
    for (let i = 0; i < 128; i++) {
      const value = sound.left[i] - dry.left[i]
      if (k === 1250 || k === 2300) largest = Math.max(largest, Math.abs(prev - value))
      if (k > 375 * 16) late = Math.max(late, Math.abs(value))
      prev = value
    }
  }
  assert(sound.scenes.some(([h]) => h === 1))
  assert(sound.scenes.some(([h]) => h === 4))
  assert.equal(sound.scenes.at(-1)[0], 0)
  assert(largest < 0.009)
  assert(late < 0.00005)
  assert.deepEqual(sound.notes, dry.notes)
})

test('the morning call leaves the whole lead attack free after a short rest', () => {
  const { habitat, sky } = atHour(7)
  const stream = live(habitat, sky)
  for (let i = 0; i < 375 * 57; i++) stream.run()
  const calls = []
  const music = []
  for (const [i, [bar, step, notes]] of stream.notes.entries()) {
    const [, call] = stream.scenes[i]
    if (call) calls.push(bar)
    if (notes.some((n) => n.row === 5)) {
      music.push(bar)
      assert.equal(call, 0, 'wildlife over the lead, bar ' + bar + ' step ' + (step + 1))
    }
  }
  assert(music.includes(9) && music.includes(14))
  assert(calls.some((bar) => bar < 3) && calls.some((bar) => bar > 9))
})
