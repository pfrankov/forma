import { test } from 'node:test'
import assert from 'node:assert/strict'
import { offline } from './offline.js'
import { Motion } from '../web/motion.js'
import { character, knots, offset, pathLength, scoreCurve } from '../web/curve.js'

function opening(seed, mode = 2) {
  let voice
  const player = offline({ seed, mode, watch: true, report: p => {
    if (p.type === 'meter' && p.chords && (p.kick || p.bass || p.voice || p.air)) voice = p
  } })
  for (let i = 0; i < 375 && !voice; i++) player.run()
  assert.equal(voice.score, mode)
  return voice
}

function contour(p) {
  return scoreCurve(p.score, p.call, p.answer, p.chords, p.rhythmA, p.rhythmB)
}

// Compare melodic and harmonic contours independently of colour or
// thickness, even if the entries begin at different points in the bar.
function distance(a, b) {
  let best = Infinity
  for (const sign of [-1, 1]) {
    for (let phase = 0; phase < knots; phase++) {
      let sum = 0
      for (let k = 0; k < knots; k++) {
        const i = 8 + 4 * k, j = 8 + 4 * ((phase + sign * k + knots) % knots)
        sum += (a[i] - b[j]) ** 2 + (a[i + 1] - b[j + 1]) ** 2
      }
      best = Math.min(best, sum)
    }
  }
  return Math.sqrt(best / knots)
}

test('a track has its own contour even with the same style, tempo and bass pattern', () => {
  const records = [3858616934, 2634502368, 3194661, 10237, 56, 5691, 15014, 782357].map(n => opening(n))
  const [a, b] = records
  assert.equal(a.style, b.style)
  assert.equal(a.bpm, b.bpm)
  assert.equal(a.rhythmA, b.rhythmA)
  assert.notEqual(a.answer, b.answer)
  const paths = records.map(contour)
  for (const [i, path] of paths.entries()) {
    assert.equal(path.length, pathLength)
    assert(path.every(Number.isFinite))
    for (const other of paths.slice(0, i)) assert(distance(path, other) > 0.08)
  }
  const replay = opening(3858616934)
  assert.deepEqual(contour(replay), paths[0])
  const left = new Motion(), right = new Motion()
  left.push(a, 2)
  right.push({ ...a, style: 3, seed: 10237, bpm: 130 }, 2)
  assert.deepEqual(left.at(a.at).slice(offset), right.at(a.at).slice(offset))
})

test('melody, harmonic support and the position of an offbeat each move the line', () => {
  const p = opening(782357)
  const a = contour(p)
  assert(distance(a, contour({ ...p, answer: p.answer + 128 })) > 0.01)
  assert(distance(a, contour({ ...p, chords: p.chords + 5 })) > 0.01)
  // Identical first step, gap lengths and count of offbeats in a different order.
  const first = contour({ ...p, rhythmA: 1 | 1 << 3 | 1 << 8 })
  const other = contour({ ...p, rhythmA: 1 | 1 << 5 | 1 << 8 })
  assert(distance(first, other) > 0.001)
})

test('Pulse distinguishes the placement of attacks across the two halves of the bar', () => {
  const p = opening(782357)
  const pattern = (a, b) => contour({ ...p, rhythmA: a, rhythmB: b }).slice(character)
  const on = pattern(1, 1)
  const across = pattern(1, 1 << 8)
  assert.deepEqual([...on], [1, 0, 1, 0])
  assert.equal(across[0], 1)
  assert(across[2] < 0 && across[2] > -1)
  const even = pattern(0x5555, 0x5555)
  assert(even.every(x => Math.abs(x) < 1e-6))
  const a = opening(3194661), b = opening(1846604600)
  for (const key of ['style', 'bpm', 'call', 'answer', 'chords']) assert.equal(a[key], b[key])
  assert(Math.abs(contour(a)[character + 2] - contour(b)[character + 2]) > 1)
})

test('manual and automatic mixes keep the incoming curve across the final downbeat', () => {
  for (const manual of [false, true]) {
    const motion = new Motion()
    let first, second, last, entered, switched, mixed = 0
    const player = offline({ mode: 2, seed: 782357, watch: true, report: p => {
      if (p.type !== 'meter') return
      motion.push(p, 2)
      const v = motion.at(p.at)
      if (last) for (let i = offset; i < v.length; i++)
        assert(Math.abs(v[i] - last[i]) < 0.0041, 'jump at ' + p.at + ', position ' + i)
      last = v
      if (!motion.score.current) return
      first ??= motion.score.current
      if (p.incoming >= 0) {
        entered ??= p.at
        second ??= motion.score.incoming
        assert.equal(motion.score.current, first)
        assert.equal(motion.score.incoming, second)
        if (p.cross > 0.1 && p.cross < 0.9) mixed++
      } else if (second) {
        switched ??= p.at
        assert.equal(motion.score.current, second)
        assert.equal(motion.score.incoming, second)
      } else assert.equal(motion.score.current, first)
    } })
    for (let i = 0; i < (manual ? 42 : 102) * player.rate / 128; i++) {
      if (manual && i === player.rate / 64) player.send('vary', 5691)
      player.run()
    }
    assert(mixed > 100 && switched > entered)
    assert(manual ? entered < 5 : entered > 60)
    assert(distance(first.curve, second.curve) > 0.08)
    assert(distance(last.subarray(offset), second.curve) < 0.035)
  }
})

test('switching to an open contour does not import the last closed score while awaiting its bar', () => {
  const loop = opening(782357), open = opening(782357, 1)
  const motion = new Motion()
  for (let i = 0; i < 500; i++) motion.push({ ...loop, at: i / 60 }, 2)
  assert(motion.at(8)[offset] > 0.8)
  motion.select(new Float32Array(pathLength))
  motion.push({ ...loop, at: 500 / 60 }, 1)
  for (const time of [8.2, 8.31, 8.35]) assert(motion.at(time).slice(offset).every(n => n === 0))
  motion.push({ ...open, at: 501 / 60 }, 1)
  const path = motion.score.current.curve
  assert(path[8] < -1 && path[8 + 4 * (knots - 1)] > 1)
})

test('trading a chord between two instruments moves only their groups of strands', () => {
  const sample = opening(5691)
  const wide = 48 | 72 << 7, narrow = 60 | 60 << 7
  const a = new Motion(), b = new Motion()
  for (let i = 0; i < 360; i++) {
    const p = { ...sample, at: i / 60, pluck: 0.035, keys: 0.035 }
    const attack = i === 12
    a.push({ ...p, pluckRange: attack ? wide : 0, keysRange: attack ? narrow : 0 }, 2)
    b.push({ ...p, pluckRange: attack ? narrow : 0, keysRange: attack ? wide : 0 }, 2)
    if (i <= 12) assert.deepEqual(a.at(p.at), b.at(p.at))
  }
  const left = a.at(6), right = b.at(6)
  assert.deepEqual(left.slice(0, 68), right.slice(0, 68))
  assert(left[69] > 0.8 && right[69] === 0)
  assert(left[73] === 0 && right[73] > 0.8)
  assert.deepEqual(left.slice(76), right.slice(76))
})

test('Sleep follows the strings even before a melody enters the phrase', () => {
  const motion = new Motion()
  let stringAttacks = 0
  const player = offline({ mode: 1, seed: 782357, watch: true, report: p => {
    if (p.type !== 'meter') return
    assert.equal(p.call | p.answer, 0)
    if (p.stringsRange) stringAttacks++
    motion.push(p, 1)
  } })
  for (let i = 0; i < 16 * player.rate / 128; i++) player.run()
  const frame = motion.at(16)
  assert(stringAttacks > 0 && frame[78] > 0.12)
  assert(Math.abs(frame[76]) > 0.01)
})

test('Neon reports the three successive pressure peaks inside a single sounding chord', () => {
  const packets = []
  const player = offline({ mode: 3, seed: 782357, watch: true, report: p => {
    if (p.type === 'meter') packets.push(p)
  } })
  for (let i = 0; i < 6 * player.rate / 128; i++) player.run()
  const peaks = ['chordLow', 'chordMiddle', 'chordHigh'].map(key => {
    assert(packets.every(p => Number.isFinite(p[key]) && p[key] >= 0), key)
    const peak = packets.reduce((a, b) => a[key] > b[key] ? a : b)
    assert(peak.strings > 0 && peak[key] > 0.005)
    return peak.at
  })
  assert(peaks[0] + 1 < peaks[1] && peaks[1] + 1 < peaks[2], peaks)
})

test('Neon follows individual fingers only while the chord is audible', () => {
  const base = opening(782357, 3)
  function pose(low, high, strings) {
    const m = new Motion()
    for (let i = 1; i <= 600; i++) {
      m.push({ ...base, at: i * .016, strings, chordLow: low, chordHigh: high }, 3)
    }
    return m.at(9.6).slice(offset)
  }
  const a = pose(.015, 0, .012), b = pose(0, .015, .012)
  assert.deepEqual(a.slice(0, character), b.slice(0, character))
  assert(a[character] > .6 && a[character + 2] === 0)
  assert(b[character] === 0 && b[character + 2] > .6)
  assert.equal(a[character + 1], b[character + 1])
  assert.deepEqual(pose(.015, 0, 0), pose(0, .015, 0))
})

test('Meditation takes its fold from the sounding bow without changing the phrase', () => {
  const base = opening(782357, 0)
  function pose(bowRing, strings) {
    const m = new Motion()
    for (let i = 1; i <= 750; i++)
      m.push({ ...base, at: i * .016, strings, bowRing }, 0)
    return m.at(12).slice(offset)
  }
  const dark = pose(-.6, .01), bright = pose(.6, .01)
  assert.deepEqual(dark.slice(0, character + 2), bright.slice(0, character + 2))
  assert(bright[character + 2] - dark[character + 2] > .7)
  assert.deepEqual(pose(-.6, 0), pose(.6, 0))
})

test('Sleep distinguishes performed string colours even before the first melody', () => {
  const a = opening(1965791004, 1), b = opening(3780860914, 1)
  assert.equal(a.call | a.answer, 0)
  assert.deepEqual(contour(a), contour(b))
  assert(a.bowLight > b.bowLight)
  function pose(packet, strings) {
    const m = new Motion()
    for (let i = 1; i <= 1200; i++)
      m.push({ ...a, ...packet, strings, at: i * .016 }, 1)
    return m.at(19.2).slice(offset)
  }
  const other = { bowPoint: b.bowPoint, bowLight: b.bowLight, bowRing: b.bowRing }
  const x = pose({}, .012), y = pose(other, .012)
  assert.deepEqual(x.slice(0, character), y.slice(0, character))
  assert(x[character + 1] - y[character + 1] > .5)
  assert.deepEqual(pose({}, 0), pose(other, 0))
})

test('late Sleep eases the broad motion without delaying a new contact', () => {
  const early = new Motion(), late = new Motion()
  const base = opening(782357, 1)
  let previous
  for (let i = 1; i <= 3600; i++) {
    const at = i * 0.016
    const touch = i === 3590
    const packet = {
      ...base, at, voice: 0.007, strings: 0.005, keys: touch ? 0.03 : 0,
      notes: touch ? 1 : 0, pitch: touch ? 60 : 0, tones: touch ? 1 : 0,
    }
    early.push({ ...packet, settled: 0 }, 1)
    late.push({ ...packet, settled: 0.75 }, 1)
    const a = early.at(at), b = late.at(at)
    assert.equal(a[8], b[8])
    assert.equal(a[11], b[11])
    if (touch) assert(b[8] > 0.01 && b[11] > 0.01)
    if (i === 3500) previous = [a[4], b[4]]
    if (i === 3600) {
      const ratio = (b[4] - previous[1]) / (a[4] - previous[0])
      assert(ratio > 0.45 && ratio < 0.65, ratio)
    }
  }
})
