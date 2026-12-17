// One sample per sixteenth. The same index in two scores always refers
// to the same part of the bar, so a mix requires no geometric matching.
export const knots = 16
export const restingWidth = 1.73
// Twelve stations, with one channel per instrument at each station.
export const wake = 84
export const spans = 12
export const accents = wake + 4 * spans
export const reflections = accents + 12
export const sheen = reflections + 4
export const chordLight = sheen + 4
export const glints = chordLight + 4
export const shares = glints + 8
export const offset = shares + 4
export const ending = 8 + 4 * knots
// The last four coordinates belong to each score independently.
// Meditation and Sleep follow the sounding strings. Sleep adds depth.
// Pulse stores two rhythm vectors, Neon the pressure within the chord
// and the presence of the upper line.
export const character = ending + 4
export const pathLength = character + 4
const angle = Math.PI / 6

function rhythm(mask, path, weight) {
  let c2 = 0, s2 = 0, c3 = 0, s3 = 0
  const accents = new Float32Array(knots)
  let count = 0, off = 0, first = 0
  for (let i = 0; i < knots; i++) {
    if (!(mask & (1 << i))) continue
    if (!count) first = i
    // Two and three turns per bar. The vector averages retain the
    // placement of syncopations even when their counts are identical.
    if (weight) {
      const a = 2 * Math.PI * i / knots
      c2 += Math.cos(2 * a)
      s2 += Math.sin(2 * a)
      c3 += Math.cos(3 * a)
      s3 += Math.sin(3 * a)
    }
    count++
    off += i % 4 === 0 ? 0 : i % 2 === 0 ? 0.5 : 1
    accents[i] += 0.65
    accents[(i + 1) % knots] += 0.175
    accents[(i + knots - 1) % knots] += 0.175
  }
  if (weight && count) {
    const scale = weight / count
    path[character] += scale * c2
    path[character + 1] += scale * s2
    path[character + 2] += scale * c3
    path[character + 3] += scale * s3
  }
  return { accents, first, swing: count ? 2 * off / count - 1 : 0 }
}

function notes(triple) {
  return [triple & 127, (triple >> 7) & 127, (triple >> 14) & 127]
}

// Sample a phrase or its harmonic support using a smooth cyclic ramp.
function read(series, t) {
  const step = t * series.length
  const i = Math.floor(step), x = step - i
  return series[i] + (series[(i + 1) % series.length] - series[i]) * x * x * (3 - 2 * x)
}

export function scoreCurve(mode, call, answer, chords, rhythmA, rhythmB) {
  const line = notes(call).concat(notes(answer)).filter(Boolean)
  const roots = Array.from({ length: 4 }, (_, i) => (chords >> (i * 6)) & 15)
  const quality = Array.from({ length: 4 }, (_, i) => (chords >> (i * 6 + 4)) & 3)
  const path = new Float32Array(pathLength)
  const low = rhythm(rhythmA, path, mode === 2 ? .36 : 0)
  const high = rhythm(rhythmB, path, mode === 2 ? .64 : 0)
  const harmonic = roots.map(n => ((n - roots[0] + 18) % 12 - 6) / 6)
  const melody = line.length ? line.map(n => Math.tanh((n - line[0]) / 6)) : harmonic
  const centre = line.length ? line.reduce((a, b) => a + b, 0) / line.length : 54
  const opening = melody[1] ?? 0
  const rise = melody[2] ?? opening
  const offsetAngle = (low.first - high.first) * 2 * Math.PI / knots
  path.set([
    1, rise, opening, Math.tanh((centre - 56) / 12),
    Math.cos(roots[0] * angle), Math.sin(roots[0] * angle),
    0.54 * low.swing + 0.46 * high.swing, Math.sin(offsetAngle),
  ])
  for (let i = 0; i < knots; i++) {
    const j = 8 + 4 * i
    const t = i / knots
    const note = read(melody, t) + 0.12 * high.accents[i]
    // Sleep runs from left to right. Even during a rest its ends stay
    // open, while the notes lengthen or shorten the interior segments.
    const x = 2 * i / (knots - 1) - 1
    path[j] = mode === 1 ? restingWidth * x + 0.103 * note * (1 - x * x) : note
    path[j + 1] = read(harmonic, t) + 0.125 * low.accents[i]
    path[j + 2] = high.accents[i] - low.accents[i]
    path[j + 3] = 0.5 * (low.accents[i] + high.accents[i]) + 0.17 * (read(quality, t) - 2)
  }
  // Intervals are circular. Keep both the direction of the response
  // and how far its last note stands from the start of the phrase.
  const answerStep = line.length > 1 ? line.at(-1) - line.at(-2) : 0
  const span = line.length ? line.at(-1) - line[0] : 0
  path.set([
    Math.sin(answerStep * angle), Math.sin((roots[3] - roots[2]) * angle),
    Math.sin((roots[2] - roots[0]) * angle), Math.cos(span * angle),
  ], ending)
  return path
}

function matches(d, mode, call, answer, chords, rhythmA, rhythmB) {
  return d && d.mode === mode && d.call === call && d.answer === answer &&
    d.chords === chords && d.rhythmA === rhythmA && d.rhythmB === rhythmB
}

// Both decks use the same path coordinates, so their physical points
// can cross the handover without restarting the incoming track.
export class ScoreShape {
  current = null
  incoming = null
  expression = new Float32Array(4)
  filtered = new Float32Array(pathLength)
  reset(held) {
    if (held) this.filtered.set(held.subarray(offset))
    else {
      this.filtered.fill(0)
      this.current = this.incoming = null
    }
  }
  deck(mode, call, answer, chords, rhythmA, rhythmB) {
    if (matches(this.current, mode, call, answer, chords, rhythmA, rhythmB)) return this.current
    if (matches(this.incoming, mode, call, answer, chords, rhythmA, rhythmB)) return this.incoming
    const curve = scoreCurve(mode, call, answer, chords, rhythmA, rhythmB)
    return { mode, call, answer, chords, rhythmA, rhythmB, curve }
  }
  move(packet, mode, dt, prev, v) {
    const silent = !(packet.kick || packet.voice || packet.bass || packet.air)
    // A requested score can wait for a downbeat. In that interval the
    // previous score is still the only one sending musical material.
    if (packet.score !== mode || !packet.chords || (!this.current && silent)) {
      for (let i = offset; i < v.length; i++) v[i] = prev[i]
      return
    }
    this.current = this.deck(mode, packet.call, packet.answer, packet.chords, packet.rhythmA, packet.rhythmB)
    const overlap = mode === 2 && packet.incoming >= 0
    this.incoming = overlap ? this.deck(mode, packet.nextCall, packet.nextAnswer, packet.nextChords,
      packet.nextRhythmA, packet.nextRhythmB) : this.current
    const a = this.current.curve, b = this.incoming.curve
    const x = overlap ? packet.cross : 0
    // The contour gathers more slowly than a change of bow colour.
    let duration = 4.84
    if (mode !== 0) {
      const scale = mode === 1 ? 4.2 + 7 * prev[offset + character + 3] : mode === 2 ? 2.06 : 4.5
      duration = 2.86 + prev[offset] * (scale - 2.86)
    }
    const rate = 1 - Math.exp(-dt / duration)
    let glide = rate, finger = rate, register = a[3]
    if (mode === 3) {
      // Brake the broad turn when several intervals reverse together.
      // The pressure of each finger can still follow its own envelope.
      const dy = this.filtered[1] - prev[offset + 1]
      const dz = this.filtered[2] - prev[offset + 2]
      const dx = this.filtered[ending] - prev[offset + ending]
      const da = this.filtered[ending + 1] - prev[offset + ending + 1]
      const delta = dy * dy + dz * dz + dx * dx + da * da
      glide /= Math.sqrt(1 + 3 * prev[offset] * delta)
      finger = 1 - Math.exp(-dt / 2.49)
      const level = Math.min(1, v[9] * 6)
      register = .34 * a[3] + level * (.63 * packet.bowPoint - .46 * packet.bowLight + .41 * packet.bowRing)
      this.expression[0] = level * Math.tanh(85 * packet.chordLow)
      this.expression[1] = level * Math.tanh(75 * packet.chordMiddle)
      this.expression[2] = level * Math.tanh(95 * packet.chordHigh)
      this.expression[3] = Math.min(1, (v[7] + v[8]) * 2.6)
    } else if (mode < 2) {
      if (mode === 0) finger = 1 - Math.exp(-dt / 3.92)
      // Common tones can stay down for several bars, including an entire
      // introduction without keys. Follow the actual string envelope.
      const level = Math.min(1, v[9] * 3)
      this.expression[0] = level * packet.bowPoint
      this.expression[1] = level * packet.bowLight
      this.expression[2] = level * packet.bowRing
      this.expression[3] = mode === 1 ? packet.settled : 0
    }
    for (let j = 0; j < pathLength; j++) {
      let value = a[j] + (b[j] - a[j]) * x
      if (j >= character && mode !== 2) value = this.expression[j - character]
      if (mode === 3 && j === 3) value = register
      const speed = j >= character && j < character + 3 ? finger : rate
      this.filtered[j] += (value - this.filtered[j]) * speed
      v[offset + j] = prev[offset + j] + (this.filtered[j] - prev[offset + j]) * (j < character ? glide : speed)
    }
  }
}
