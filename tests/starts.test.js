import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Starts, leadOf } from '../web/starts.js'
import { profile, offline } from './offline.js'
import { traceReader, Timeline } from '../web/trace.js'
import { entrance, names, explain } from '../web/decisions.js'
import { report } from '../web/inspect-report.js'

const compiled = new WebAssembly.Module(
  readFileSync(
    new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
  ),
)
const instance = await WebAssembly.instantiate(compiled)
const reader = traceReader(instance)
function history() {
  const data = new Map()
  globalThis.localStorage = {
    setItem(k, v) {
      data.set(k, v)
    },
    getItem(k) {
      return data.get(k) ?? null
    },
  }
  return data
}
function musicalData(settings, seed) {
  const tape = new Timeline(reader)
  const sound = offline({
    settings,
    seed,
    report(p) {
      if (p.type === 'trace') tape.accept(p)
    },
  })
  sound.send('trace', true)
  return [sound, tape, tape.bars.get(1)[0]]
}
test('preview and retry reserve one start, playback commits once, fixed examples ignore history', () => {
  const data = history()
  const p = profile(2)
  const starts = new Starts()
  const first = starts.prepare(instance, p, 782357, false)
  assert.equal(first, 782357)
  assert.equal(starts.prepare(instance, profile(2, 1), first, false), first)
  assert.equal(data.size, 0)
  starts.played()
  const key = 'forma.openings.2'
  const entry = data.get(key)
  assert.equal(JSON.parse(entry).length, 16)
  starts.played()
  assert.equal(data.get(key), entry)
  const next = new Starts()
  const fresh = next.prepare(instance, p, 782357, false)
  assert.notEqual(fresh, first)
  assert.equal(next.prepare(instance, p, fresh, false), fresh)
  // Pinning supersedes a preview that was never heard.
  const pin = next.prepare(instance, p, 782357, true)
  assert.equal(pin, first)
  next.played()
  assert.equal(data.get(key), entry)
  assert.equal(next.prepare(instance, p, 0, true), 0)
  for (const mode of [0, 1, 3]) {
    assert.equal(next.prepare(instance, profile(mode), 782357, false), first)
    next.played()
  }
  assert.deepEqual(
    [...data.keys()].sort(),
    [0, 1, 2, 3].map((m) => 'forma.openings.' + m),
  )
  assert.equal(data.get(key), entry)
})
test('a blocked store, corrupt data and quota failures never prevent a fresh start', () => {
  const p = profile(2)
  for (const text of ['null', 'bad', '[]', '[1,2,3,4]', '[0.1]', '9'.repeat(65536)]) {
    const data = history()
    data.set('forma.openings.2', text)
    const starts = new Starts()
    assert.equal(starts.prepare(instance, p, 1, false), 1)
  }
  for (const read of [true, false]) {
    globalThis.localStorage = {
      getItem() {
        if (!read) throw Error('Denied')
        return null
      },
      setItem() {
        throw Error('Full')
      },
    }
    const starts = new Starts()
    assert.equal(starts.prepare(instance, p, 1, false), 1)
    starts.played()
    assert.notEqual(starts.prepare(instance, p, 1, false), 1)
  }
})
test('consecutive cold starts use the heard instruments, roles and real notes from the same score', () => {
  const data = history()
  const ids = [10, 11, 12, 13, 27, 28, 29, 30, 36, 37, 38, 39, 43, 44, 45, 46]
  const gestures = new Set(),
    styles = new Set(),
    lead = new Set(),
    bass = new Set(),
    tempos = new Set()
  const prior = new Map()
  const grounds = new Set()
  let previous, previousGesture, previousGround
  for (let i = 0; i < 64; i++) {
    const starts = new Starts()
    const controls = profile(2)
    const random = Math.imul(6981535, i + 1) >>> 0
    const seed = starts.prepare(instance, controls, random, false)
    const [sound, tape, slot] = musicalData(controls, seed)
    assert.equal(slot.seed, seed)
    starts.played()
    const codes = JSON.parse(data.get('forma.openings.2'))
    const code = codes[0]
    assert.equal(codes[4 + slot.style], code)
    assert.equal(codes[15] & 7, Math.ceil(slot.lead_voice / 64))
    assert.equal((codes[15] >>> 3) & 7, Math.ceil(slot.kick_voice / 64))
    assert.equal(slot.style, code & 3)
    assert.equal(slot.ground, (code >>> 2) & 3)
    assert.equal(slot.entrance, 1 + ((code >>> 4) & 15))
    const voices = [1, 2].includes(slot.ground) ? [52, 53, 54, 55, 48, 49] : ids
    assert.equal(slot.main_patch, voices[(code >>> 8) & 15])
    assert.equal(slot.low_patch, 31 + ((code >>> 12) & 15))
    assert.equal(slot.root % 12, (code >>> 16) & 15)
    assert.equal(slot.kit, (code >>> 20) & 15)
    assert.equal(slot.rhythm, (code >>> 24) & 15)
    assert.equal(slot.motif, (code >>> 28) & 7)
    assert.equal(Math.round(slot.bpm), sound.node.dsp.tempo())
    assert.notEqual(slot.style, previous)
    assert.notEqual(slot.entrance, previousGesture)
    assert.notEqual(slot.main_patch, prior.get(slot.style))
    prior.set(slot.style, slot.main_patch)
    if (slot.ground) assert.notEqual(slot.ground, previousGround)
    grounds.add(slot.ground)
    previousGround = slot.ground
    previous = slot.style
    previousGesture = slot.entrance
    styles.add(slot.style)
    gestures.add(slot.entrance)
    lead.add(slot.main_patch)
    bass.add(slot.low_patch)
    tempos.add(slot.bpm)
    assert(entrance(slot).includes(names[slot.low_patch].toLocaleLowerCase('ru')))
    assert(slot.notes.length > 0)
    assert.equal(slot.rejected, 0)
    for (const s of tape.bars.get(1)) {
      if (s.drums !== 0x1111) assert.doesNotMatch(explain(s, 0), /четыре ровные|1, 5, 9 и 13/)
      for (const layer of s.layers) {
        assert(layer.available > 0)
        if (layer.model) {
          assert.equal(layer.file, null)
          assert.equal(layer.index, -1)
          const text = report('signal', tape, s, layer.row)
          assert.match(text, /Синтез/)
          assert.doesNotMatch(text, /NaN|undefined/)
          const samples = s.layers.filter((n) => n.row === layer.row && !n.model)
          assert.equal((text.match(/Доступно в записи/g) || []).length, samples.length)
          if (samples.length) {
            assert.match(text, /Синтез и локальные сэмплы/)
            assert(samples.every((n) => text.includes(n.file)))
          } else assert.doesNotMatch(text, /локальные сэмплы/i)
        } else assert.match(layer.file, /\.wav$/)
      }
    }
  }
  assert.equal(grounds.size, 4)
  assert.equal(styles.size, 4)
  assert.equal(gestures.size, 8)
  assert.equal(lead.size, 22)
  assert.equal(bass.size, 8)
  assert(tempos.size >= 10)
})
test('authored sets keep their transport and starting style, including all eight route slots', () => {
  history()
  const p = profile(2)
  p[1] = 117
  p.splice(55, 4, 48, 16, 8, 0xfffe)
  for (let i = 1; i <= 8; i++) {
    const starts = new Starts()
    const seed = starts.prepare(instance, p, i, false)
    const [sound, , slot] = musicalData(p, seed)
    starts.played()
    assert.equal(slot.style, 2)
    assert.equal(sound.node.dsp.tempo(), 117)
  }
})
test('the quiet and cinematic starts vary without any kits or forced syncopation for sleep', () => {
  const data = history()
  for (const mode of [0, 1, 3]) {
    let last = 0
    const shapes = new Set()
    for (let i = 0; i < 12; i++) {
      const starts = new Starts()
      const params = profile(mode)
      const seed = starts.prepare(instance, params, i * 977, false)
      const [, v, s] = musicalData(params, seed)
      starts.played()
      const [code] = JSON.parse(data.get('forma.openings.' + mode))
      assert.equal(s.entrance, 1 + ((code >>> 4) & 15))
      assert.equal(s.root % 12, (code >>> 16) & 15)
      assert.notEqual(s.entrance, last)
      assert(entrance(s))
      last = s.entrance
      shapes.add(last)
      for (const bar of v.bars.values())
        for (const at of bar) {
          if (!at) continue
          assert(at.notes.every((n) => n.row >= 4))
          if (mode === 1) assert.equal(at.sync_at, 0)
        }
    }
    assert.equal(shapes.size, 4)
  }
})

test('the same band in house keeps four distinct grooves in the player and inspector', () => {
  const p = profile(2)
  p[1] = 120
  p.splice(55, 4, 48, 16, 1, 3)
  const hands = new Set()
  const starts = new Set()
  const band = new Set()
  const labels = ['Октавы', 'Ломаная бочка', 'Длинный аккорд', 'Тресильо']
  for (const [i, seed] of [1236108899, 4149183938, 1922530698, 4148716045].entries()) {
    const [, tape, s] = musicalData(p, seed)
    assert.equal(s.house_feel, i + 1)
    assert.equal(s.bpm, 120)
    assert.equal(s.style, 3)
    assert.equal(s.entrance, 5)
    assert(report('form', tape, s, 5).includes(labels[i]))
    band.add([s.main_patch, s.low_patch, s.reply_patch, s.kit, s.root].join(':'))
    hands.add([s.harmony, s.bass].join(':'))
    starts.add([s.drums, s.hats, s.backbeat].join(':'))
    for (const bar of tape.bars.values())
      for (const item of bar) {
        if (!item) continue
        assert.equal(item.house_feel, s.house_feel)
        for (const row of [0, 1, 2, 3, 4, 5, 6]) {
          const why = explain(item, row)
          assert(why && !/undefined|NaN/.test(why))
          if (row === 5 && item.notes.filter((n) => n.row === row).length === 2)
            assert.doesNotMatch(why, /три голоса аккорда вместе/)
        }
      }
  }
  assert.equal(band.size, 1)
  assert.equal(hands.size, 4)
  assert.equal(starts.size, 4)
})

test('a house-only file keeps its tempo and remembers the last groove after reload', () => {
  const p = profile(2)
  p[1] = 124
  p.splice(55, 4, 48, 16, 1, 3)
  const entries = history()
  const styles = new Set()
  let prior = 0
  for (let i = 0; i < 96; i++) {
    const page = new Starts()
    const seed = page.prepare(instance, p, Math.imul(97783, i + 1), false)
    const [, , slot] = musicalData(p, seed)
    page.played()
    const saved = JSON.parse(entries.get('forma.openings.2'))
    assert.equal(slot.bpm, 124)
    assert.equal(slot.style, 3)
    assert.equal(slot.house_feel, 1 + ((saved[7] >>> 26) & 3))
    assert.notEqual(slot.house_feel, prior)
    styles.add(slot.house_feel)
    prior = slot.house_feel
  }
  assert.equal(styles.size, 4)
})

test('old eight-word Pulse history is carried over once, only on successful start', () => {
  const data = history()
  const key = 'forma.openings.2'
  const settings = profile(2)
  const page = new Starts()
  page.prepare(instance, settings, 89581, false)
  page.played()
  const prior = JSON.parse(data.get(key)).slice(0, 8)
  data.set(key, JSON.stringify(prior))
  const next = new Starts()
  const chosen = next.prepare(instance, settings, 89581, false)
  assert.notEqual(chosen, 89581)
  assert.deepEqual(JSON.parse(data.get(key)), prior)
  next.played()
  const saved = JSON.parse(data.get(key))
  assert.equal(saved.length, 16)
  assert.equal(saved[1], prior[0])
  assert.equal(saved[7], prior[7])
  for (const code of [saved[0], prior[0]]) {
    const lane = leadOf(code)
    const gesture = (code >>> 4) & 7
    const word = saved[8 + (lane >>> 2)]
    assert.equal((word >>> (8 * (lane % 4) + gesture)) & 1, 1)
  }
})

test('twelve-word history migrates at playback and remembers seven older leads including zero', () => {
  const data = history()
  const key = 'forma.openings.2'
  const p = profile(2)
  let entropy = 1816227
  const played = []
  for (let i = 0; i < 24; i++) {
    const page = new Starts()
    // The opening with compact instrument ID zero is part of this
    // migration fixture. The rest exercise the expanded launch policy.
    entropy = i ? (Math.imul(entropy, 1664525) + 1013904223) >>> 0 : 36
    if (i === 4) {
      const old = JSON.parse(data.get(key)).slice(0, 12)
      assert.equal((old[3] >>> 8) & 15, 0)
      data.set(key, JSON.stringify(old))
      const preview = new Starts()
      preview.prepare(instance, p, entropy, false)
      preview.clear()
      assert.equal(data.get(key), JSON.stringify(old))
    }
    const before = data.get(key)
    const seed = page.prepare(instance, p, entropy, false)
    assert.equal(data.get(key), before)
    const code = instance.exports.start_traits(seed) >>> 0
    page.played()
    played.unshift(code)
    const saved = JSON.parse(data.get(key))
    assert.equal(saved.length, 16)
    assert.deepEqual(saved.slice(0, Math.min(i + 1, 4)), played.slice(0, 4))
    const older = played.slice(4, 11)
    let packed = saved[14]
    for (const entry of older) {
      assert.equal(packed % 23, leadOf(entry) + 1)
      packed = Math.floor(packed / 23)
    }
    assert.equal(packed, 0)
    if (i === 4) {
      assert.equal(saved[14], 1)
      const old = JSON.parse(before)
      for (let j = 8; j < 12; j++) assert.equal((saved[j] & old[j]) >>> 0, old[j])
    }
  }
})

test('a complete cycle frees just that voice, including the high bit of a word', () => {
  const data = history()
  const key = 'forma.openings.2'
  const params = profile(2)
  const dsp = new WebAssembly.Instance(compiled).exports
  new Float32Array(dsp.memory.buffer, dsp.parameters(), params.length).set(params)
  let picked = 0
  for (let i = 1; i <= 512; i++) {
    const code = dsp.start_traits(i)
    if ((code & 0x0370) === 0x0370 && leadOf(code) < 16) {
      picked = i
      break
    }
  }
  assert(picked)
  const page = new Starts()
  assert.equal(page.prepare(instance, params, picked, false), picked)
  const word = 8 + ((dsp.start_traits(picked) >>> 10) & 3)
  const prior = Array(8).fill(0).concat(Array(4).fill(0x7f5a2b01))
  data.set(key, JSON.stringify(prior))
  page.played()
  const after = JSON.parse(data.get(key))
  assert.equal(after[word], 0x805a2b01)
  for (let i = 8; i < 12; i++) if (i !== word) assert.equal(prior[i], after[i])
})

test('reloading on identical entropy still refreshes the 40 candidate scores', () => {
  const data = history()
  const params = profile(2)
  params[1] = 120
  params.splice(55, 4, 48, 16, 1, 3)
  const seeds = new Set()
  const sounds = new Set()
  for (let i = 0; i < 96; i++) {
    const page = new Starts()
    seeds.add(page.prepare(instance, params, 512175014, false))
    page.played()
    const saved = JSON.parse(data.get('forma.openings.2'))
    sounds.add((saved[0] >>> 4) & 255)
    assert.equal(saved.length, 16)
  }
  assert(seeds.size > 40)
  assert.equal(sounds.size, 4 * 8)
})

test('two close house records take different breaks without changing their original lineups', () => {
  const grids = [],
    pedals = []
  for (const [seed, kind, entry, summary] of [
    [3494539911, 4, 7, /Между ударами бочки/],
    [3982512942, 3, 11, /Чередование хэтов/],
  ]) {
    const [s, tape, initial] = musicalData(profile(2), seed)
    assert.deepEqual(
      [initial.bpm, initial.main_patch, initial.kit, initial.subject, initial.house_feel],
      [124, 46, 12, 3, 3],
    )
    const beats = []
    let response = 0
    for (let i = 0; i < 42 * 375; i++) {
      s.run()
      const t = tape.head
      if (!t?.actual || !s.node.dsp.score_step() || t.bar < 17 || t.bar > 20) continue
      assert.equal(t.breakdown, kind)
      assert.equal(t.kit, initial.kit)
      assert.equal(t.main_patch, initial.main_patch)
      assert.equal(t.sparse, 1)
      if (t.step === 0) assert.match(report('form', tape, t, 5), summary)
      if (t.bar === 18 && t.step === 0) pedals.push(t.open)
      beats.push(t.notes.filter((n) => n.row <= 2).map((n) => n.row))
      if (t.notes.some((n) => n.row === 5)) {
        assert.equal(t.bar, 19)
        assert.equal(t.step + 1, entry)
        assert.equal(t.edit, 3)
        assert(!t.notes.some((n) => n.row === 4))
        response++
      }
    }
    assert.equal(response, 1)
    assert.equal(beats.length, 64)
    assert.equal(tape.bars.get(21)[0].breakdown, 0)
    grids.push(beats)
  }
  assert.notDeepEqual(grids[0], grids[1])
  assert.equal(pedals.length, 2)
  assert.equal(pedals[0], 0)
  assert(pedals[1] > 0)
})

test('the repeated bass softens and sustains while the cymbal closes under a pitched attack', () => {
  const [, minimal] = musicalData(profile(2), 782357)
  const one = minimal.bars.get(1)
  const bass = (at) => one[at].notes.find((n) => n.row === 4)
  assert.deepEqual([2, 5, 10].map((at) => bass(at).note), [36, 36, 39])
  assert(bass(5).level < bass(2).level && bass(5).seconds > bass(2).seconds)
  assert(bass(5).seconds + bass(5).delay < 4 * 15 / one[5].bpm)
  const hat = (s) => s.layers.find((n) => n.row === 2)
  assert(hat(one[2]).level < hat(one[6]).level)
  assert(hat(one[2]).gate < hat(one[6]).gate && hat(one[6]).gate < 0.05)

  const [, deep] = musicalData(profile(2), 3194661)
  const pickup = deep.bars.get(1)
  const key = pickup[10].layers.find((n) => n.row === 5)
  assert.match(key.file, /^felt-/)
  assert(key.exciter_mix < 0.12 && key.attack < 0.012)
  assert(pickup[0].notes.find((n) => n.row === 4).seconds > 0.95)
})

test('deep house carries the shape of the melody through a drop, even on one bass and drum kit', () => {
  const breaks = []
  for (const [seed, patch, method, why] of [
    [3858616934, 45, 1, /слабую долю риффа/],
    [2634502368, 30, 2, /Длинная мелодическая дуга/],
  ]) {
    const [s, tape, first] = musicalData(profile(2), seed)
    assert.deepEqual(
      [first.bpm, first.kit, first.low_patch, first.subject],
      [114, 10, 34, method],
    )
    const bars = []
    for (let i = 0; i < 45 * 375; i++) {
      s.run()
      const t = tape.head
      if (!t?.actual || !s.node.dsp.score_step() || t.bar < 16 || t.bar > 20) continue
      assert.equal(t.main_patch, patch)
      assert.equal(t.breakdown, 4 + method)
      assert.equal(t.house_feel, 0)
      if (t.step === 0) {
        assert.match(report('form', tape, t, 4), why)
        bars.push(t)
      }
      assert.equal(
        t.notes.some((n) => n.row === 4),
        Boolean(t.bass & (1 << t.step)),
      )
      assert.equal(
        t.notes.some((n) => n.row === 0),
        Boolean(t.drums & (1 << t.step)),
      )
      if (t.bar === 18 && t.notes.some((n) => n.row === 4) && t.step < 4)
        assert(t.notes.find((n) => n.row === 4).seconds >= 0.7)
    }
    assert.equal(bars.length, 5)
    assert.equal(tape.bars.get(21)[0].breakdown, 0)
    assert.deepEqual(
      bars.map((b) => b.bass),
      method === 1
        ? [0x4804, 0x0804, 0x2004, 0x0804, 0x4804]
        : [0x2804, 0x0804, 0x0801, 0x0801, 0x2804],
    )
    breaks.push(bars.map((b) => b.drums))
  }
  assert.notDeepEqual(breaks[0], breaks[1])
})

test('quiet starts refresh with constant entropy and use the families actually cast at entry', () => {
  const store = history()
  for (const mode of [0, 1, 3]) {
    const p = profile(mode)
    const key = 'forma.openings.' + mode
    let last = 0
    const seeds = new Set()
    const colours = new Set()
    for (let i = 0; i < 48; i++) {
      const page = new Starts()
      const seed = page.prepare(instance, p, 782357, false)
      seeds.add(seed)
      const known = store.get(key)
      assert.equal(page.prepare(instance, p, seed, false), seed)
      assert.equal(store.get(key), known)
      page.played()
      const saved = JSON.parse(store.get(key))
      assert.equal(saved.length, 5)
      const stamp = saved[4] & 0xfff
      assert.equal(saved[4] >>> 12, last)
      colours.add([stamp & 7, (stamp >>> 3) & 7].join('/'))
      if (i < 2) {
        const [, , h] = musicalData(p, seed)
        assert.equal(stamp & 7, Math.ceil(h.lead_voice / 64))
        assert.equal((stamp >>> 3) & 7, Math.ceil(h.chord_voice / 64))
        assert.equal((stamp >>> 6) & 7, Math.ceil(h.bass_voice / 64))
        assert.equal((stamp >>> 9) & 7, Math.ceil(h.reply_voice / 64))
      }
      last = stamp
    }
    assert.equal(seeds.size, 48)
    assert(colours.size >= 12)
    // A score-only history must survive a preview unchanged.
    const old = JSON.parse(store.get(key)).slice(0, 4)
    store.set(key, JSON.stringify(old))
    const page = new Starts()
    page.prepare(instance, p, 782357, false)
    assert.equal(store.get(key), JSON.stringify(old))
    page.played()
    const saved = JSON.parse(store.get(key))
    assert.deepEqual(saved.slice(1, 4), old.slice(0, 3))
    assert.equal(saved[4] >>> 12, 0)
  }
})

test('the last four launches, old lead digits and both ensemble casts migrate exactly once', () => {
  const data = history()
  const key = 'forma.openings.2'
  const params = profile(2)
  const dsp = instance.exports
  new Float32Array(dsp.memory.buffer, dsp.parameters(), params.length).set(params)
  const played = [782357, 614971, 3194661, 89581].map(seed => dsp.start_traits(seed) >>> 0)
  const previous = [...played, ...played, 12, 34, 56, 78, 0x70653420, 0x120004]
  data.set(key, JSON.stringify(previous))
  const page = new Starts()
  const seed = page.prepare(instance, params, 782357, false)
  const cast = dsp.opening_cast(seed)
  assert.equal(data.get(key), JSON.stringify(previous))
  page.played()
  const saved = JSON.parse(data.get(key))
  assert.equal(saved.length, 16)
  assert.deepEqual(saved.slice(1, 4), played.slice(0, 3))
  let older = saved[14]
  for (const lead of [leadOf(played[3]), 0, 2, 4, 3, 5, 6]) {
    assert.equal((older % 23) - 1, lead)
    older = Math.floor(older / 23)
  }
  assert.equal(older, 0)
  assert.equal(saved[15], (previous[13] & 4095) * 4096 + cast)
  page.played()
  assert.deepEqual(JSON.parse(data.get(key)), saved)
})

test('a 15-word opening retains all brass, older digits and the cast when picked voices join', () => {
  const store = history(), key = 'forma.openings.2'
  const params = profile(2), dsp = instance.exports
  new Float32Array(dsp.memory.buffer, dsp.parameters(), params.length).set(params)
  const played = [782357, 614971, 3194661, 89581].map(seed => dsp.start_traits(seed) >>> 0)
  const oldDigits = [20, 17, 1, 16, 4, 9, 15]
  const prior = oldDigits.reduceRight((n,i) => 21*n+i,0)
  const masks = [0x42, 0x5, 0x18, 0x01, 0x81f10422]
  const initial = [...played,...played,...masks,prior,0x120004]
  store.set(key,JSON.stringify(initial))
  const p = new Starts()
  p.prepare(instance, params, 10237, false)
  p.clear()
  assert.deepEqual(JSON.parse(store.get(key)),initial)
  const selected = p.prepare(instance,params,10237,false)
  p.played()
  const now = JSON.parse(store.get(key))
  assert.equal(now.length,16)
  assert.equal(now[15], 4*4096+dsp.opening_cast(selected))
  for(let i=0;i<5;i++) assert.equal((now[8+i] & masks[i])>>>0,masks[i])
  let chain=now[14]
  for (const digit of [leadOf(played[3])+1,...oldDigits.slice(0,6)]) {
    assert.equal(chain%23,digit)
    chain=Math.floor(chain/23)
  }
  assert.equal(chain,0)
  assert.equal(leadOf(dsp.start_traits(10237)),21)
  assert.equal(leadOf(dsp.start_traits(56)),20)
})
