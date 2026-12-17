import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { profile, offline } from './offline.js'
import { partOrder } from '../web/profile.js'
import { traceReader, Timeline } from '../web/trace.js'
import { names, hit } from '../web/decisions.js'
import { report } from '../web/inspect-report.js'

const module = new WebAssembly.Module(
  readFileSync(
    new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
  ),
)
const reader = traceReader(await WebAssembly.instantiate(module))

test('the acoustic grid and instrument names describe the performed attacks, including silent intros', () => {
  for (const mode of [0, 1]) {
    const timbres = new Set()
    let attacks = 0
    let intros = 0
    for (const seed of [512175014, 1965791004, 300043529, 1874367213, 2251144958, 782357]) {
      const tape = new Timeline(reader)
      const s = offline({
        mode,
        seed,
        report(packet) {
          if (packet.type !== 'trace') return
          const slot = tape.accept(packet)
          if (slot.intro) {
            assert.equal(slot.harmony, 0)
            assert.equal(slot.lead, 0)
            intros++
          }
          const melody = slot.notes.filter((n) => n.row === 5)
          assert.equal(hit(slot.harmony, slot.step), melody.length > 0)
          for (const note of melody) {
            assert.equal(note.instrument, slot.main_patch)
            assert(report('form', tape, slot, 5).includes(names[note.instrument]))
            timbres.add(note.instrument)
            attacks++
          }
          for (const note of slot.notes.filter((n) => n.row === 6))
            assert.equal(note.instrument, slot.reply_patch)
        },
      })
      s.send('trace', true)
      for (let i = 0; i < 375 * (mode === 0 ? 13 : 6); i++) s.run()
    }
    assert(intros > 0)
    assert(attacks > 0)
    if (mode === 0) {
      for (const patch of [0, 3, 8]) assert(timbres.has(patch))
      assert(timbres.has(4) || timbres.has(5))
    }
  }
})

test('four sleep registers are audible in the actual ensemble and stay restrained', () => {
  // Keep the same score and available chairs. Compare the ensemble with
  // and without the keyboard signal, from its first attack for 3 seconds.
  for (const [seed, patch, onset] of [
    [512175014, 2],
    [2963190197, 4],
    [3780860914, 5],
    [2222265766, 5, .619],
    [3490163080, 5, 1.705],
    [4020972193, 5, .832],
    [2251144958, 47],
  ]) {
    const tape = new Timeline(reader)
    let start
    const wet = offline({
      mode: 1,
      seed,
      report(p) {
        if (p.type !== 'trace') return
        const t = tape.accept(p)
        for (const n of t.notes.filter((v) => v.row === 5)) {
          assert.equal(n.instrument, patch)
          assert.equal(n.instrument, t.main_patch)
          assert(report('form', tape, t, 5).includes(names[patch]))
          const path = report('signal', tape, t, 5)
          if (patch === 2) assert.match(path, /магнитный звукосниматель/)
          if (patch === 47) assert.match(path, /Два язычка фисгармонии/)
          start ??= Math.round((t.elapsed + n.delay) * wet.rate)
        }
        assert.equal(t.sync_at, 0)
      },
    })
    const settings = profile(1)
    settings[11] = 0
    const muted = offline({ mode: 1, seed, settings })
    wet.send('trace', true)
    let total = 0
    let line = 0
    let attack = 0
    let background = 0
    for (let k = 0; k < wet.rate * 55; k += 128) {
      wet.run()
      muted.run()
      if (!start) continue
      if (k >= start + 3 * wet.rate) break
      for (let j = 0; j < 128; j++) {
        if (k + j < start) continue
        if (k + j < start + .12 * wet.rate) {
          attack += wet.left[j] ** 2 + wet.right[j] ** 2
          background += muted.left[j] ** 2 + muted.right[j] ** 2
        }
        line += (wet.left[j] - muted.left[j]) ** 2 + (wet.right[j] - muted.right[j]) ** 2
        total += wet.left[j] ** 2 + wet.right[j] ** 2
      }
    }
    const ratio = line / total
    assert(
      start > 0 && ratio > 0.014 && ratio < 0.22,
      JSON.stringify({ seed, patch, start, ratio }),
    )
    // The first chord can still be opening. Check the hammer's first
    // 120 ms against that same chord, separately from the three-second tail.
    if (onset !== undefined) {
      assert(Math.abs(start / wet.rate - onset) < .001, JSON.stringify({ seed, start }))
      assert(attack < 4 * background && ratio < .1, JSON.stringify({ seed, attack, background, ratio }))
    }
  }
})

// Project a window of the actual mono sum onto a note or one of its partials.
function listen(player, from, seconds, midi, window = 0.1) {
  const rate = player.rate
  const start = Math.round(from * rate)
  const signal = new Float32Array(Math.round(seconds * rate))
  for (let k = 0; k < start + signal.length; k += 128) {
    player.run()
    for (let i = Math.max(0, start - k); i < Math.min(128, start + signal.length - k); i++)
      signal[k + i - start] = (player.left[i] + player.right[i]) / 2
  }
  return function partial(at, harmonic) {
    const n = Math.round(window * rate)
    const omega = (2 * Math.PI * 440 * 2 ** ((midi - 69) / 12) * harmonic) / rate
    let x = 0, y = 0
    for (let i = 0; i < n; i++) {
      const value = signal[Math.round(at * rate) + i] * (1 - Math.cos(2 * Math.PI * i / (n - 1)))
      x += value * Math.cos(omega * i)
      y += value * Math.sin(omega * i)
    }
    return 2 * Math.hypot(x, y) / n
  }
}

test('the Neon solo keeps the body of both notes under a bright pressure crest', () => {
  const settings = profile(3)
  for (const id of partOrder) if (id !== 9) settings[2 + id] = 0
  // The two peaks sit on opposite sides of the G4 to D5 leap. Check
  // both the held pitch and the third partial on the rendered signal.
  for (const [pitch, from, seconds] of [[67, 5.38, 1.83], [74, 7.51, 1.43]]) {
    const voice = offline({ mode: 3, seed: 4155677242, settings })
    const partial = listen(voice, from, seconds, pitch, 0.08)
    let body = 0, edge = 0
    for (let at = 0; at + 0.08 <= seconds; at += 0.04) {
      body = Math.max(body, partial(at, 1))
      edge = Math.max(edge, partial(at, 3))
    }
    const ratio = edge / body
    assert(body > 0.03 && ratio > 0.2 && ratio < 0.42, JSON.stringify({ pitch, body, ratio }))
  }
})

test('a short treble strike keeps its pitch through the octave and twelfth', () => {
  const settings = profile(0, 0, -2)
  for (const id of partOrder) if (id !== 9) settings[2 + id] = 0
  for (const rate of [44100, 48000, 96000]) {
    const player = offline({ mode: 0, seed: 441190378, settings, rate })
    const d5 = listen(player, 1.376, 0.3, 74, 0.043)
    const attack = d5(0.001, 1)
    const octave = d5(0.001, 2) / attack
    const twelfth = d5(0.001, 3) / attack
    const tail = d5(0.22, 1)
    assert(
      octave > 0.1 && octave < 0.5 && twelfth > 0.05 && twelfth < 0.35,
      JSON.stringify({ rate, attack, tail, octave, twelfth }),
    )
    assert(attack > 0.035 && tail > 0.015 && tail < attack)
    assert(d5(0.22, 2) / tail < octave && d5(0.22, 3) / tail < twelfth)
  }
  // The warmer grand an octave below still needs a distinct hammer.
  const d4 = listen(offline({ mode: 0, seed: 1031205429, settings }), 0.8285, 0.1, 62, 0.043)
  assert(d4(0.001, 2) > 0.4 * d4(0.001, 1))
})

test('the upper nylon pluck keeps its pitch above the ringing twelfth', () => {
  const settings = profile(0, 0, -2)
  for (const id of partOrder) if (id !== 6) settings[2 + id] = 0
  const player = offline({ mode: 0, seed: 782357, settings })
  const partial = listen(player, 33.576, 0.26, 72)
  for (const at of [0.025, 0.16]) {
    const body = partial(at, 1)
    const edge = partial(at, 3) / body
    assert(body > 0.009 && edge > 0.2 && edge < 0.63, JSON.stringify({ at, body, edge }))
  }
})

test('the sleeping ensemble keeps the F4 body beside its sustained twelfth', () => {
  const partial = listen(offline({ mode: 1, seed: 782391 }), 23, 6, 65)
  let body = 0, ring = 0
  for (let i = 0; i < 60; i++) {
    body += partial(i / 10, 1) ** 2
    ring += partial(i / 10, 3) ** 2
  }
  const presence = Math.sqrt(body / 60)
  const ratio = Math.sqrt(ring / body)
  assert(presence > 0.007 && ratio > 0.5 && ratio < 1.25, JSON.stringify({ presence, ratio }))
})

test('a held Sleep chord keeps its slow swell without flutter on the C4 octave', () => {
  const settings = profile(1, 0, -2)
  for (const id of partOrder) if (id !== 10) settings[2 + id] = 0
  const player = offline({ mode: 1, seed: 1965791004, settings })
  // D3, C4 and F4 are held throughout. Compare changes 10 ms and
  // half a second apart, relative to the level of the same partial.
  const partial = listen(player, 25, 6, 60, .042)
  const samples = Array.from({ length: 590 }, (_, i) => partial(i / 100, 2))
  const rms = Math.sqrt(samples.reduce((total, a) => total + a * a, 0) / samples.length)
  function motion(lag) {
    let sum = 0
    for (let i = lag; i < samples.length; i++) sum += Math.abs(samples[i] - samples[i - lag])
    return sum / ((samples.length - lag) * rms)
  }
  assert(rms > .03 && rms < .05, rms)
  assert(motion(1) < .13, motion(1))
  assert(motion(50) > .4 && motion(50) < .65, motion(50))
})

test('bright harp strings lose their held octave without losing the initial contact', () => {
  const settings = profile(0, 0, -2)
  for (const id of partOrder) if (id !== 7) settings[2 + id] = 0
  for (const [seed, start, midi] of [[774554151, 0.832, 65], [1936384902, 5.38, 69]]) {
    const partial = listen(offline({ mode: 0, seed, settings }), start, 0.72, midi)
    const body = (at) => Math.hypot(...[1, 2, 3, 4, 5].map(h => partial(at, h)))
    const attack = body(0.005)
    const middle = body(0.21) / attack
    const tail = body(0.55) / attack
    const octave = partial(0.55, 2) / partial(0.005, 2)
    assert(attack > 0.008 && middle > tail && tail > 0.23 && tail < 0.42 && octave < 0.4,
      JSON.stringify({ seed, attack, middle, tail, octave }))
  }
})
