import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { profile, offline } from './offline.js'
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
  for (const [seed, patch] of [
    [512175014, 2],
    [2963190197, 4],
    [3780860914, 5],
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
    for (let k = 0; k < wet.rate * 55; k += 128) {
      wet.run()
      muted.run()
      if (!start) continue
      if (k >= start + 3 * wet.rate) break
      for (let j = 0; j < 128; j++) {
        if (k + j < start) continue
        line += (wet.left[j] - muted.left[j]) ** 2 + (wet.right[j] - muted.right[j]) ** 2
        total += wet.left[j] ** 2 + wet.right[j] ** 2
      }
    }
    const ratio = line / total
    assert(
      start > 0 && ratio > 0.014 && ratio < 0.22,
      JSON.stringify({ seed, patch, start, ratio }),
    )
  }
})
