import { test } from 'node:test'
import assert from 'node:assert/strict'
import { offline, profile } from './offline.js'
import { Motion } from '../web/motion.js'
import { accents, chordLight, glints, offset, reflections, shares, sheen, wake, spans } from '../web/curve.js'
import { partOrder } from '../web/profile.js'
import { Player } from '../web/audio.js'

function run(a, seconds) {
  for (let i = 0; i < seconds * a.rate; i += 128) a.run()
}
function measured(mode, rate = 48000, settings = profile(mode), { seed, dry } = {}) {
  const packets = []
  const engine = offline({
    mode,
    rate,
    settings,
    seed,
    dry,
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
test('the stereo returns arrive after the keys and vanish in the dry comparison', () => {
  const settings = profile(2)
  for (const id of partOrder) if (id !== 9) settings[2 + id] = 0
  const seed = 1846604600
  for (const rate of [44100, 48000, 96000]) {
    const wet = measured(2, rate, settings, { seed })
    const dry = measured(2, rate, settings, { seed, dry: true })
    run(wet.engine, 1)
    run(dry.engine, 1)
    const first = (field) => wet.packets.find((p) => p[field] > 0.00001)?.at
    const start = first('keys'), beat = 60 / wet.packets.at(-1).bpm
    assert(Math.abs(first('echoRight') - start - beat / 2) < 0.02)
    assert(Math.abs(first('echoLeft') - start - beat * 0.75) < 0.02)
    assert(dry.packets.every((p) => p.echoLeft === 0 && p.echoRight === 0))
    assert.deepEqual(wet.packets.map(p => p.keys), dry.packets.map(p => p.keys))
  }
})

test('echo lights only its own side after arrival and leaves no new pitch', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.05)
  const quiet = new Motion(), ring = new Motion()
  let prev = new Float32Array(4)
  for (let i = 0; i < 160; i++) {
    const p = { ...packets[0], at: 0.016 * i, echoLeft: 0, echoRight: 0 }
    quiet.push(p, 2)
    ring.push({ ...p, echoRight: i >= 5 && i < 15 ? 0.02 : 0 }, 2)
    const a = quiet.at(p.at), b = ring.at(p.at)
    if (i <= 5) assert.deepEqual(a, b)
    assert.deepEqual(a.subarray(0, reflections), b.subarray(0, reflections))
    assert.deepEqual(a.subarray(shares), b.subarray(shares))
    const light = b.subarray(reflections, shares)
    assert.equal(light[0] + light[2], 0)
    assert(Math.abs(light[1] - prev[1]) < 0.065)
    assert(0.036 * Math.abs(light[3] - prev[3]) < 0.0041)
    if (i === 15) assert(light[1] > 0.4 && light[3] > 0 && light[3] < light[1])
    prev = light
  }
  assert(prev[1] < 0.001 && prev[3] < 0.01)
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

test('Meditation lights each voice only after it sounds, ahead of the slow fold', () => {
  const { engine, packets } = measured(0)
  run(engine, 10.4)
  const ring = new Motion(), muted = new Motion()
  for (const p of packets) {
    ring.push(p, 0)
    muted.push({ ...p, pluck: 0 }, 0)
  }
  // The first samples can precede the registered note by a meter interval.
  const start = packets.find(p => p.pluck > 0).at
  const keys = packets.find(p => p.keys > 0).at
  assert.equal(ring.at(start - .004)[sheen], 0)
  assert.equal(ring.at(start)[sheen], 0)
  assert(ring.at(start + .08)[sheen] > .1)
  const early = ring.at(start + .24)
  assert(early[sheen] > .3 && early[70] < .04)
  assert(early[sheen + 2] > .2 && early[sheen + 3] === 0)
  assert.equal(muted.at(start + .24)[sheen], 0)
  assert.equal(ring.at(keys)[sheen + 1], 0)
  const reply = ring.at(keys + .24)
  assert(reply[sheen] > .1 && reply[sheen + 1] > .25)
  assert.deepEqual(reply.slice(sheen + 1, chordLight), muted.at(keys + .24).slice(sheen + 1, chordLight))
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

test('Neon lights the played register only after a sounding attack', () => {
  const { engine, packets } = measured(3)
  run(engine, 17.2)
  const ring = new Motion(), unstruck = new Motion()
  const entries = [], heights = []
  let key = 0
  for (const p of packets) {
    ring.push(p, 3)
    // Keep the same levels and chord. A sustained level cannot invent an attack.
    unstruck.push({ ...p, pluckRange: 0, keysRange: 0 }, 3)
    const v = ring.at(p.at)
    assert(unstruck.at(p.at).subarray(glints, shares).every(x => x === 0))
    if (p.at <= 14.416) assert.equal(v[glints], 0)
    if (p.at < 14) key = Math.max(key, v[glints + 4])
    if (p.pluckRange) entries.push([p.at, p.pluckRange & 127])
    if (entries.length > heights.length && p.at - entries.at(-1)[0] > 0.09) {
      assert(v[glints] > 0.25)
      heights.push(v[glints + 1] / v[glints])
    }
  }
  assert(key > 0.3)
  assert.deepEqual(entries, [[14.416, 68], [15.904, 63], [16.816, 65]])
  assert(heights[0] > heights[2] && heights[2] > heights[1])
  const held = ring.at(17).slice()
  ring.clear(held)
  assert.deepEqual(ring.at(100), held)
  const quiet = { ...packets.at(-1), pluck: 0, keys: 0, pluckRange: 0, keysRange: 0 }
  for (let i = 1; i <= 180; i++) ring.push({ ...quiet, at: 100 + i / 60 }, 3)
  assert(ring.at(103).subarray(glints, shares).every(x => x === 0))
})

test('Neon follows renewed pressure within one D5 and releases it in the rest', () => {
  const { engine, packets } = measured(3, 48000, profile(3), { seed: 3194661 })
  run(engine, 10)
  const motion = new Motion(), entries = []
  const sample = new Map()
  for (const p of packets) {
    motion.push(p, 3)
    if (p.keysRange) entries.push(p.keysRange & 127)
    sample.set(p.at, motion.at(p.at)[glints + 4])
  }
  assert.deepEqual(entries, [72, 74])
  const crest = sample.get(8.736)
  assert(crest > 1.12 * sample.get(8.256))
  assert(crest < sample.get(7.488) && sample.get(9.792) < 0.04)
})

test('a repeated key cannot relight the previous pitch before its own attack', () => {
  const { engine, packets } = measured(3)
  run(engine, 0.04)
  const start = glints + 4
  for (const decay of [0, 0.003]) {
    const held = new Motion(), reply = new Motion()
    for (let i = 0; i < 48; i++) {
      const keys = i ? decay * Math.exp(-i / 21) : 0.02
      const frame = { ...packets[1], at: i * 0.016, keys, keysRange: i ? 0 : 60 * 129 }
      held.push(frame, 3)
      reply.push(i < 32 ? frame : { ...frame, keys: 0.02, keysRange: i === 32 ? 72 * 129 : 0 }, 3)
    }
    for (const t of [0.496, 0.504, 0.512])
      assert.deepEqual(reply.at(t).slice(start, shares), held.at(t).slice(start, shares))
    assert(reply.at(0.65)[start] > 0.25)
    assert(reply.at(0.65)[start + 1] > 0)
  }
})

test('a new voicing cannot bend the previous note before its attack', () => {
  const { engine, packets } = measured(2, 48000, profile(2), { seed: 15014 })
  run(engine, 33.8)
  const hit = packets.find(p => p.at > 33 && p.keysRange === (50 | (72 << 7)))
  assert(hit && hit.at < 33.41)
  const played = new Motion(), omitted = new Motion()
  for (const p of packets) {
    // Keep the continuous signal, level, count and clock identical.
    // Only the register and harmony of the arriving hand change.
    played.push(p, 2)
    omitted.push(p === hit ? { ...p, keysRange: 0, registers: 0, tones: 0 } : p, 2)
  }
  for (const seconds of [-.015, -.011, -.005, -.001, 0]) {
    const at = hit.at + seconds
    assert.deepEqual(played.at(at), omitted.at(at))
  }
  assert.equal(played.at(hit.at)[chordLight], 0)
  assert(played.at(hit.at + .05)[chordLight] > 0.05)
  assert(played.at(hit.at + .22)[chordLight] > 0.4)
  assert.equal(omitted.at(hit.at + .22)[chordLight], 0)
})

test('Pulse joins adjacent fingers, follows sounding keys and distinguishes a bass attack from a tail', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.04)
  function play(gap, bassPitch, release, volume = 0.022) {
    const motion = new Motion()
    for (let i = 0; i < 80; i++) {
      const keysRange = i === 2 ? 50 * 129 : i === 2 + gap ? 72 * 129 : 0
      motion.push({
        ...packets[1], at: i * 0.016, keysRange,
        keys: i >= 2 && i < release ? volume : 0,
        bass: 0.03, bassPitch: i === 3 ? bassPitch : 0,
      }, 2)
    }
    return motion
  }
  const together = play(1, 38, 55), keys = play(1, 0, 55), short = play(1, 38, 15)
  const rest = play(4, 38, 55), muted = play(1, 38, 55, 0)
  const at = t => together.at(t).slice(chordLight, glints)
  assert(at(.048).every(x => x === 0))
  const peak = at(.25)
  assert(peak[0] > keys.at(.25)[chordLight])
  assert(peak[2] / peak[0] > keys.at(.25)[chordLight + 2] / keys.at(.25)[chordLight])
  assert.deepEqual(at(.2), short.at(.2).slice(chordLight, glints))
  assert(at(.73)[0] > 0.1 && short.at(.73)[chordLight] < 0.02)
  for (let i = 0; i < 80; i++) {
    const t = i * 0.016
    assert.equal(rest.at(t)[chordLight], 0)
    assert.equal(muted.at(t)[chordLight], 0)
  }
})

test('a delayed key, a string and a pluck are separate sources at the output clock', () => {
  const { engine, packets } = measured(0)
  run(engine, 11)
  const arrivals = packets.filter(p => p.notes > 0)
  assert.equal(arrivals[1].pitch, 60)
  assert(arrivals[1].at >= 0.12 && arrivals[1].at < 0.14)
  assert.equal(arrivals[2].pitch, 67)
  assert(arrivals[2].at >= 0.34 && arrivals[2].at < 0.36)
  assert(packets.some(p => p.at < 1 && p.strings > 0 && !p.keys && !p.pluck))
  assert(packets.some(p => p.pluck > 0 && p.keys === 0 && p.strings > 0))
  assert(packets.some(p => p.keys > 0 && p.strings > 0 && p.at >= 10))
  assert(packets.every(p => p.at >= 10 || p.keys === 0))
})

test('the jazz chord bends five fixed groups of strands while a single note bends one', () => {
  const packets = []
  const music = offline({ mode: 2, seed: 5691, watch: true,
    report: p => { if (p.type === 'meter') packets.push(p) } })
  run(music, 1.2)
  const full = packets.find(p => p.notes === 5)
  assert(full && full.pitch === 72 && full.at > 0.7 && full.at < 0.74)
  assert.equal(full.style, 3)
  assert.equal(full.ground, 3)
  const bands = [3, 5, 8, 10, 12]
  assert.equal(full.registers, bands.reduce((mask, i) => mask | (1 << i), 0))
  const first = new Motion(), second = new Motion()
  const note = { ...full, notes: 1, registers: 1 << 12 }
  first.push(full, 2)
  second.push(note, 2)
  assert(first.at(full.at)[12] > 0.5 && second.at(full.at)[12] === 0)
  const bent = (value) => Array.from(value.slice(24, 40)).flatMap((x, i) => x > 0 ? [i] : [])
  assert.deepEqual(bent(first.at(full.at)), [])
  let at = full.at
  for (let i = 0; i < 36; i++) {
    at += 0.016
    const sustain = { ...full, at, notes: 0, pitch: 0, registers: 0 }
    first.push(sustain, 2)
    second.push(sustain, 2)
    assert.deepEqual(bent(first.at(at)), bands)
    assert.deepEqual(bent(second.at(at)), [12])
    assert.equal(first.at(at)[36], second.at(at)[36])
  }
  const held = first.at(at).slice()
  assert(held[27] > held[36] && held[36] > 0)
  first.clear(held)
  first.push({ ...note, at: 90 }, 2)
  assert.deepEqual(first.at(89), held)
  assert(first.at(90)[4] - held[4] < 0.025)
})

test('the dance arrangements follow the two decks instead of jumping on a style change', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.5)
  const ring = new Motion()
  const sample = packets.at(-1)
  for (let n = 0; n < 600; n++) {
    ring.push({ ...sample, at: n / 60, style: 1, incoming: 3, cross: n < 300 ? 0 : 0.6 }, 2)
    const v = ring.at(n / 60)
    if (n === 300) assert(v[17] > 0.95 && v[19] < 0.02)
    if (n === 599) assert(v[17] > 0.39 && v[17] < 0.43 && v[19] > 0.57 && v[19] < 0.61)
  }
})

test('a kick carries the light continuously and a silent mixer sends no pitches', () => {
  const settings = profile(2)
  for (const id of [8, 15, 9, 6]) settings[2+id] = 0
  const { engine, packets } = measured(2, 48000, settings)
  run(engine, 2)
  assert(packets.every(p => !p.notes && !p.pitch && !p.registers && !p.tones && !p.bassPitch))
  const ring = new Motion()
  for (const p of packets) ring.push(p, 2)
  assert.equal(ring.at(2)[4], 0)
  assert.equal(ring.at(2)[5], 0)
  assert(ring.at(2).slice(40, shares).every(x => x === 0))
  assert.deepEqual(Array.from(ring.at(2).slice(shares, offset)), [0, 0, 1, 0])
  assert(ring.at(2).slice(offset).every(x => x === 0))
  const next = packets.at(-1).at + 0.016
  ring.push({ ...packets.at(-1), kick: 1, at: next }, 2)
  const frame = ring.at(next)
  assert(frame[0] > 0.6 && frame[5] > 0 && frame[5] < 0.06)
  assert(frame[51] < 0.01)
  assert(frame.slice(24, 40).every(x => x === 0))
  for (let i = 1; i <= 8; i++) ring.push({ ...packets.at(-1), at: next + i * 0.016 }, 2)
  assert(ring.at(next + 0.128)[51] > frame[51])
})

test('fractional frames join smoothly at the output clock without inventing peaks', () => {
  const { engine, packets } = measured(2)
  run(engine, 1.6)
  const ring = new Motion()
  for (const p of packets) ring.push(p, 2)
  const dx = 0.0001
  for (let i = 2; i < packets.length - 2; i++) {
    const t = packets[i].at
    const a = ring.at(t).slice()
    const b = ring.at(packets[i + 1].at).slice()
    const left = ring.at(t - dx).slice()
    const right = ring.at(t + dx).slice()
    const middle = ring.at((t + packets[i + 1].at) / 2)
    for (let j = 0; j < a.length; j++) {
      assert(middle[j] >= Math.min(a[j], b[j]) && middle[j] <= Math.max(a[j], b[j]))
      assert(Math.abs(right[j] - 2 * a[j] + left[j]) < 0.0002, 'corner at ' + t + ', channel ' + j)
    }
  }
})

// Sample the live worklet, with neither the inspector nor its forecast open.
function phrasing(mode, seed, times) {
  const ring = new Motion(), visits = []
  let last
  const music = offline({ mode, seed, watch: true, report: p => {
    if (p.type !== 'meter') return
    ring.push(p, mode)
    const v = ring.at(p.at)
    if (last) for (let i = 24; i < v.length; i++) assert(Math.abs(v[i] - last[i]) < 0.065)
    if (p.at >= times[visits.length]) visits.push({ ...p, shape: v.slice(40, 64) })
    last = v
  } })
  run(music, times.at(-1) + 0.1)
  assert.equal(visits.length, times.length)
  return visits
}

test('a rest in the upper voice cannot switch the whole scene or erase the recent chord', () => {
  const [opening, rest, repeat] = phrasing(2, 782357, [3.15, 6.6, 10.8])
  assert(opening.shape[2] > rest.shape[2] && repeat.shape[2] > rest.shape[2])
  assert(rest.shape[0] > 0.4 && rest.shape[1] > 0.2)
  // The C, E flat and G of the opening and the D at 3.456 seconds all
  // contribute while the hands rest. Returning keys change their balance.
  const imprint = ({ shape }) => Array.from(shape.slice(12), (x, i) => x > 0.015 ? i : -1).filter(i => i >= 0)
  assert.deepEqual(imprint(rest), [0, 1, 2, 9])
  assert(rest.shape[21] > 0.25)
  assert.deepEqual(imprint(repeat), [0, 1, 2, 9])
  assert(repeat.shape[12] > rest.shape[12] && repeat.shape[14] < rest.shape[14])
})

test('the plucked intro, the bass entry and the first kicks have independent weight', () => {
  const [intro, bass, all] = phrasing(2, 15014, [5, 24, 60])
  assert.equal(intro.shape[0], 0)
  assert.equal(intro.shape[1], 0)
  assert(intro.shape[2] > 0.3)
  assert(bass.shape[0] === 0 && bass.shape[1] > 0.4)
  assert(all.shape[0] > 0.35 && all.shape[1] > 0.4)
  assert(intro.shape[4] === 0 && intro.shape[5] === 0)
  assert(Math.hypot(bass.shape[4], bass.shape[5]) > 0.12)
})

test('the same levels and onset count keep the individual pitches, including at a rest', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.2)
  const sample = packets.at(-1)
  const a = new Motion(), b = new Motion()
  for (let i = 0; i < 600; i++) {
    const hit = i < 150 && i % 25 === 0
    const shared = { ...sample, at: i / 60, notes: +hit, registers: hit ? 256 : 0, pitch: hit ? 60 : 0 }
    a.push({ ...shared, tones: hit ? 1 : 0 }, 2)
    b.push({ ...shared, tones: hit ? 2 : 0 }, 2)
  }
  const left = a.at(10), right = b.at(10)
  assert.deepEqual(left.slice(0, 52), right.slice(0, 52))
  assert(left[52] > 0.5 && right[59] > 0.5 && left[59] === 0 && right[52] === 0)
})

test('an isolated attack travels down its own fibres after the sound, then dissipates', () => {
  const { engine, packets } = measured(2)
  run(engine, .2)
  const quiet = { ...packets[0], pluck: 0, keys: 0, strings: 0, soloist: 0, kick: 0, bass: 0 }
  const voices = ['pluck', 'keys', 'strings', 'soloist']
  const arrival = []
  for (const mode of [2, 1]) {
    for (const [part, name] of voices.entries()) {
      const motion = new Motion()
      const peak = new Float32Array(spans), when = new Float32Array(spans)
      for (let i = 0; i <= 560; i++) {
        const at = i * .016
        motion.push({ ...quiet, score: mode, at, [name]: i >= 10 && i < 20 ? .02 : 0 }, mode)
        const v = motion.at(at)
        for (let j = 0; j < spans; j++) {
          const k = wake + 4 * j
          for (let channel = 0; channel < 4; channel++) {
            if (i <= 10 || channel !== part) assert.equal(v[k + channel], 0)
          }
          if (v[k + part] > peak[j]) {
            peak[j] = v[k + part]
            when[j] = at
          }
        }
        if (i === 12) assert(motion.at(.159).slice(wake, accents).every(x => x === 0))
      }
      assert(peak.at(-1) > .015)
      assert(when.every((time, j) => !j || time > when[j - 1]))
      assert(motion.at(8.96).slice(wake, accents).every(x => x < .003))
      if (mode === 2) arrival.push(when.at(-1))
      else assert(when.at(-1) > arrival[part] + .4)
    }
  }
})

test('large-scale motion is bounded through audible attacks and the gaps between them', () => {
  for (const [mode, seed] of [[2, 5691], [2, 10237], [0, 782357], [1, 782357], [3, 782357]]) {
    const ring = new Motion()
    let prev, hits = 0, frames = 0
    const music = offline({ mode, seed, watch: true, report: p => {
      if (p.type !== 'meter') return
      ring.push(p, mode)
      const frame = ring.at(p.at)
      if (p.tones || p.bassPitch) hits++
      if (prev) for (let i = 40; i < frame.length; i++) {
        if ((i >= 48 && i < 52) || (i >= accents && i < shares)) continue
        // Only the travelling local envelope has the faster response.
        const limit = i >= wake && i < accents ? .060 : .0041
        assert(Math.abs(frame[i] - prev[i]) < limit, JSON.stringify([mode, seed, i, p.at]))
      }
      prev = frame
      frames++
    } })
    run(music, 24)
    assert(frames >= 1400 && hits > 0)
    assert(prev[3] >= 0 && prev[4] > 0 && prev[43] > 0.15)
  }
})

test('one chord leaves short local highlights, separated from the slow shape memory', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.16)
  const base = packets.at(-1)
  const still = new Motion(), struck = new Motion()
  let peak = 0
  for (let i = 0; i < 135; i++) {
    const p = { ...base, at: i * 0.016, tones: 0, registers: 0 }
    still.push(p, 2)
    struck.push(i === 2 ? { ...p, tones: 1 | 1 << 7, registers: 1 << 8 | 1 << 10 } : p, 2)
    const a = still.at(p.at), b = struck.at(p.at)
    if (i <= 2) assert.deepEqual(a, b)
    // The two members are neighbours on the circle of fifths.
    assert(b.subarray(accents + 2, shares).every(n => n === 0))
    assert.deepEqual(a.subarray(shares), b.subarray(shares))
    peak = Math.max(peak, b[accents], b[accents + 1])
  }
  const last = struck.at(2.15)
  assert(peak > 0.16 && peak < 0.31)
  assert(last[accents] < 0.002 && last[accents + 1] < 0.002)
  assert(last[52] > 0.04 && last[53] > 0.04)
})

test('the actual mixer leads a continuous trajectory through a fast third selection', () => {
  const motion = new Motion()
  const fields = ['stillShare', 'sleepShare', 'pulseShare', 'neonShare']
  let mode = 2, previous, midway = false, triple = false, settled = false
  const engine = offline({ mode, seed: 782357, watch: true, report: p => {
    if (p.type !== 'meter') return
    const raw = fields.map(key => p[key])
    assert(Math.abs(raw.reduce((n, v) => n + v, 0) - 1) < 0.001)
    motion.push(p, mode)
    const values = motion.at(p.at).slice(shares, offset)
    assert(Math.abs(values.reduce((n, v) => n + v, 0) - 1) < 0.00001)
    for (let i = 0; i < 4; i++) {
      assert(values[i] >= 0 && values[i] <= 1)
      if (previous) assert(Math.abs(previous[i] - values[i]) <= 0.31 * 0.016 + 0.00001)
      assert(Math.abs(raw[i] - values[i]) < 0.115, JSON.stringify({ at: p.at, raw, values }))
    }
    if (p.at < 2) assert.deepEqual(Array.from(values), [0, 0, 1, 0])
    if (p.at > 4 && p.at < 4.1) midway ||= values[2] > 0.45 && values[3] > 0.45
    if (p.at > 5 && p.at < 6) triple ||= values[2] > 0.1 && values[3] > 0.1 && values[0] > 0.1
    if (p.at > 18) settled ||= values[0] === 1 && values[2] === 0 && values[3] === 0
    previous = values
  } })
  for (let i = 0; i < 19 * engine.rate / 128; i++) {
    if (i === 750 || i === 1688) {
      mode = i === 750 ? 3 : 0
      engine.send('params', profile(mode))
    }
    engine.run()
  }
  assert(midway && triple && settled)
})

test('requesting another score cannot release the playing dance style ahead of the mix', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.05)
  const sample = { ...packets.at(-1), style: 1, ground: 2, incoming: -1 }
  const leaving = new Motion(), unchanged = new Motion()
  for (let i = 1; i <= 600; i++) {
    const packet = { ...sample, at: i * 0.016 }
    leaving.push(packet, i < 600 ? 2 : 3)
    unchanged.push(packet, 2)
  }
  const end = 600 * 0.016
  const weights = (motion, t) => motion.at(t).slice(16, 24)
  const held = weights(unchanged, end)
  assert(held[1] > 0.99 && held[6] > 0.99)
  assert.deepEqual(weights(leaving, end), held)
  const next = { ...sample, pulseShare: 0.8, neonShare: 0.2, at: end + 0.016 }
  leaving.push(next, 3)
  const current = weights(leaving, next.at)
  assert(current[1] < held[1] && current[1] > 0.996)
  const entering = new Motion()
  entering.push({ ...next, score: 3 }, 2)
  assert(weights(entering, next.at).every(x => x === 0))
})

test('the first audible share starts a small continuous turn in either direction', () => {
  const { engine, packets } = measured(2)
  run(engine, 0.1)
  const sample = packets.at(-1)
  for (const source of [1, 2]) {
    const motion = new Motion()
    let previous = 0
    for (const [i, entering] of [0, 0.002, 0.009, 0.012, 0.016].entries()) {
      const at = (i + 1) * 0.016
      const sleepShare = source === 1 ? 1 - entering : entering
      motion.push({ ...sample, at, sleepShare, pulseShare: 1 - sleepShare }, source)
      const position = motion.at(at)[shares + 3 - source]
      if (i < 2) assert.equal(position, 0)
      else assert(position > previous && position < entering)
      previous = position
    }
  }
})

test('quiet voices still move the threads after a long session', () => {
  const { engine, packets } = measured(1)
  run(engine, 0.1)
  const packet = { ...packets.at(-1), bass: 0.0003, pluck: 0.0001, keys: 0, voice: 0.0003 }
  const recent = new Motion(), late = new Motion()
  const start = recent.at(0).slice()
  const paths = [4, 5, 64, 65, 66]
  for (const k of paths) start[k] = 4096
  late.clear(start)
  for (let i = 1; i <= 3750; i++) {
    packet.at = i * 0.016
    recent.push(packet, 1)
    late.push(packet, 1)
  }
  const before = recent.at(60), after = late.at(60)
  for (const k of paths) {
    assert(before[k] > 0, 'missing signal ' + k)
    assert(Math.abs(after[k] - start[k] - before[k]) <= 0.00025, 'lost motion ' + k)
  }
  const held = late.at(59.6).slice()
  late.clear(held)
  assert.deepEqual(late.at(90), held)
  packet.at = 90
  late.push(packet, 1)
  for (const k of paths) assert(Math.abs(late.at(90)[k] - held[k]) < 0.01)
  late.clear()
  late.push(packet, 1)
  const fresh = new Motion()
  fresh.push(packet, 1)
  assert.deepEqual(late.at(90), fresh.at(90))
})
