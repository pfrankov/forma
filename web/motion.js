import { ScoreShape, offset, pathLength, character, wake, spans, accents, shares, reflections, sheen, chordLight, glints } from './curve.js'

// Envelopes are integrated once per audio packet, never once per video
// frame. A delayed screen reads two adjacent states at the output clock.
const ease = (a, b, dt, up, down) => a + (b - a) * (1 - Math.exp(-dt / (b > a ? up : down)))
const knee = (x) => x / Math.sqrt(1 + x * x)
const response = [0.15, 0.36, 0.04, 0.105]
const lowGain = [275, 116, 48, 65]
const toneGain = [113, 87, 43, 70]
const speed = [0.111, 0.047, 0.193, 0.082]
const rise = [0.24, 0.42, 0.135, 0.205]
const hold = [0.58, 1.1, 0.24, 0.49]
const relax = [1.46, 3.05, 0.57, 1.28]
const contacts = [7, 8, 12, 15] // pluck, keyboard, chord spread, low end
const bounded = (x) => Math.min(1, Math.max(0, x))
export const channels = offset + pathLength

// A shared tangent on either side of a packet. At a turning point
// come to rest instead of overshooting a note, a colour or a position.
const tangent = (a, b) => a * b <= 0 ? 0 : 2 * a * b / (a + b)

// The twelve positions follow the circle of fifths. Each played pitch
// leaves a local impression. New notes gradually replace that history.
// Neither a rest nor a section boundary instructs the surface to reset.
class MusicalMemory {
  target = new Float32Array(20)
  inertia = new Float32Array(20)
  clear(held) {
    this.target.fill(0)
    if (held) {
      this.target.set(held.subarray(40, 48))
      this.target.set(held.subarray(52, 64), 8)
    }
    this.inertia.set(this.target)
  }
  move(packet, mode, dt, p, v) {
    const { tones, registers, bassPitch, bpm } = packet
    const target = this.target
    target[0] = knee(2.75 * v[0] + 0.52 * v[3])
    target[1] = v[1]
    target[2] = knee(v[2] * 1.5 + 0.45 * v[7] + 0.3 * v[8])
    target[3] = knee(1.65 * (v[0] + v[1] + v[2] + v[3]))

    // A broad change takes several beats. Bound its velocity as well
    // as damping it: a full chord cannot throw the whole image sideways.
    const beat = bpm > 0 ? 60 / bpm : 0
    const scale = 1.04 + 0.76 * beat + (mode === 1 ? 0.64 : 0)
    const gather = 1 - Math.exp(-dt / scale)
    const follow = 1 - Math.exp(-dt / (scale * 0.79))
    const limit = dt * 0.31 / scale
    for (let i = 0; i < target.length; i++) {
      const index = i < 8 ? 40 + i : 44 + i
      this.inertia[i] += (target[i] - this.inertia[i]) * gather
      v[index] = p[index] + limit * knee((this.inertia[i] - p[index]) * follow / limit)
    }

    // Integrate first and take new pitch targets at the packet boundary.
    // Interpolating the previous interval must not anticipate an attack.
    if (bassPitch) {
      const phase = Math.PI * ((bassPitch * 7) % 12) / 6
      const gain = 0.21 + 0.13 * v[1]
      target[4] += (Math.cos(phase) - target[4]) * gain
      target[5] += (Math.sin(phase) - target[5]) * gain
    }
    if (tones) {
      const top = 31 - Math.clz32(registers)
      const low = 31 - Math.clz32(registers & -registers)
      const gain = 0.18 + 0.15 * v[2] + 0.08 * v[8]
      target[6] += ((low + top - 15) / 15 - target[6]) * gain
      target[7] += ((top - low) / 15 - target[7]) * gain
      for (let i = 0; i < 12; i++) {
        const hit = (tones >> ((i * 7) % 12)) & 1
        target[8 + i] += (hit - target[8 + i]) * gain
      }
    }
  }
}

// A chord shared by different instruments occupies different strands.
// x = register, y = width, z = activity, w = melodic motion.
const ranges = ['pluckRange', 'keysRange', 'stringsRange', 'soloistRange']
class Parts {
  target = new Float32Array(16)
  inertia = new Float32Array(16)
  clear(held) {
    if (held) this.target.set(held.subarray(68, wake))
    else this.target.fill(0)
    this.inertia.set(this.target)
  }
  move(packet, mode, dt, p, v) {
    const rate = 1 - Math.exp(-dt / (mode === 2 ? 1.05 : mode === 1 ? 2.7 : 1.65))
    const steer = this.target
    // The strings turn the entire cross section. They respond early
    // but have a lower speed limit than the lighter inside edge.
    const bow = mode === 0 ? 1 - Math.exp(-dt / 0.57) : rate
    const breath = mode === 0 ? 1 - Math.exp(-dt / 0.88) : rate
    for (let i = 0; i < 16; i++) {
      const j = 68 + i
      const cap = dt * (mode === 0 && i === 10 ? 0.085 : 0.214)
      const lag = i === 10 ? bow : i === 14 ? breath : rate
      this.inertia[i] += (steer[i] - this.inertia[i]) * lag
      v[j] = p[j] + cap * knee((this.inertia[i] - p[j]) * lag / cap)
    }
    // Only the light follows short attacks. Read the preceding
    // sounding levels so a future note cannot brighten a rest.
    if (p[shares] > 0) {
      const strike = 1 - Math.exp(-dt / 0.105)
      const sustain = 1 - Math.exp(-dt / 0.16)
      const slope = 2.11 * dt
      for (let i = 0; i < 4; i++) {
        const k = sheen + i
        const step = (p[7 + i] - p[k]) * (i < 2 ? strike : sustain)
        v[k] = p[k] + slope * knee(step / slope)
      }
    } else v.fill(0, sheen, chordLight)
    // Queue the new registers only after the preceding interval has ended.
    for (let i = 0; i < 4; i++) {
      const j = 4 * i, span = packet[ranges[i]]
      const level = v[7 + i]
      if (span) {
        const lo = span & 127, hi = span >> 7
        const next = knee((lo + hi - 118) / 27)
        steer[j + 3] = knee((next - steer[j]) * 2.1)
        steer[j] = next
        steer[j + 1] = knee((hi - lo) / 9)
      }
      steer[j + 2] = level
    }
  }
}

// The synthesizer approaches its next mix exponentially. Round the two
// ends of that trajectory and limit the speed when resuming after a gap.
// These coordinates travel through the same ring as the audible notes.
const shareFields = ['stillShare', 'sleepShare', 'pulseShare', 'neonShare']
class Scene {
  measured = new Float32Array(4)
  target = new Float32Array(4)
  move(packet, dt, previous, values) {
    let sum = 0, held = 0
    for (let i = 0; i < 4; i++) {
      // A quadratic shoulder joins the flat tail at 0.4% to the linear
      // response at 2%, with matching slopes on both sides.
      const raw = bounded(packet[shareFields[i]])
      const end = Math.min(raw, 1 - raw)
      const edge = Math.max(0, end - 0.004)
      const share = (end < 0.02 ? edge * edge / 0.032 : end - 0.012) / 0.976
      const x = raw < 0.5 ? share : 1 - share
      this.measured[i] = x + 0.26 * x * (1 - x) * (2 * x - 1)
      sum += this.measured[i]
      held += previous[shares + i]
    }
    // Round the initial acceleration over a few packets, keeping the
    // combined response close to the time of the audible handover.
    // Settle all shares together so a three-way mix still sums to one.
    let change = 0
    for (let i = 0; i < 4; i++) {
      this.measured[i] /= sum
      change = Math.max(change, Math.abs(this.measured[i] - this.target[i]))
    }
    const gather = change < .00004 || !held ? 1 : 1 - Math.exp(-dt / .045)
    let distance = 0
    for (let i = 0; i < 4; i++) {
      this.target[i] += gather * (this.measured[i] - this.target[i])
      distance = Math.max(distance, Math.abs(this.target[i] - previous[shares + i]))
    }
    const rate = distance < 0.00004 || !held
      ? 1
      : Math.min(1 - Math.exp(-dt / .145), 0.31 * dt / distance)
    for (let i = 0; i < 4; i++) {
      const k = shares + i
      values[k] = previous[k] + rate * (this.target[i] - previous[k])
    }
  }
}

// Two local lights in Neon. The stroke starts only after the attack
// reaches the meter. Store position and tilt weighted by radiance so
// overlapping notes share a centre instead of snapping to a new pitch.
class Highlights {
  next = new Float32Array(8)
  energy = new Float32Array(2)
  level = new Float32Array(2)
  height = new Float32Array(2)
  tilt = new Float32Array(2)

  clear(held) {
    this.next.set(held.subarray(glints, shares))
    this.energy.fill(0)
    this.level.fill(0)
  }

  move(packet, dt, v) {
    const playing = packet.score === 3 && packet.neonShare > 0
    // The cubic reads one sample beyond the interval for its tangent.
    // Finish that sample from the previous signal before accepting a hit.
    const next = this.next
    v.set(next, glints)
    for (let i = 0; i < 2; i++) {
      const j = 4 * i
      const energy = this.energy[i]
      if (energy || next[j] > 0.0001) {
        const remaining = energy * Math.exp(-dt / (i ? 0.65 : 0.49))
        const phase = 1 - remaining
        const rise = Math.min(1, 6.45 * phase)
        const envelope = rise * rise * (3 - 2 * rise)
        const level = this.level[i]
        // A second swell on a held key can light the same crease again.
        // Use only the measured level from the previous packet. A pluck
        // keeps its short release, and neither part can invent an attack.
        const pressure = i ? 0.51 * phase * phase * phase * level * level * level : 0
        const light = remaining * envelope * level + pressure * remaining / (0.027 + remaining)
        const attack = i ? 0.073 : 0.056
        const rate = 1 - Math.exp(-dt / (energy ? attack : 0.25))
        next[j] += rate * (light - next[j])
        next[j + 1] += rate * (light * this.height[i] - next[j + 1])
        next[j + 2] += rate * (light * phase - next[j + 2])
        next[j + 3] += rate * (light * this.tilt[i] - next[j + 3])
        this.energy[i] = remaining < 0.0001 || !playing ? 0 : remaining
      } else next.fill(0, j, j + 4)

      // The level and register belong to the same packet. A repeated
      // attack must not light the previous pitch during interpolation.
      this.level[i] = playing ? knee(i ? packet.keys * 320 : packet.pluck * 240) : 0
      const span = packet[ranges[i]]
      if (playing && span) {
        const pitch = 0.5 * ((span & 127) + (span >> 7))
        const height = knee((pitch - 66) / 8)
        // After a rest the next note starts its own gesture.
        const interval = energy > 0.008 ? height - this.height[i] : 0
        this.tilt[i] = knee(2.65 * interval - 0.36 * height)
        this.height[i] = height
        this.energy[i] = 1
      }
    }
    // Keep the chord's pitch-class glints. A note on its own now
    // has a distinct light source on the instrument's sheet.
    const solo = (packet.pluckRange || packet.keysRange) && !packet.stringsRange && !packet.soloistRange
    return playing && solo ? 0.31 - 0.215 * packet.neonShare : 0.31
  }
}

// Keep the range of one hand together if its fingers land in adjacent
// meter windows. A simultaneous low attack draws light along the fold.
const fingerWindow = .036
class ChordLight {
  next = new Float32Array(4)
  onset = -1
  bass = -1
  low = 0
  high = 0
  peak = 0
  support = 0
  power = 0
  age = 0
  pitch = 0
  width = 0
  speed = 1

  clear(held) {
    this.next.set(held.subarray(chordLight, chordLight + 4))
    this.onset = this.bass = -1
    this.peak = this.support = this.power = 0
    this.low = this.high = this.age = 0
    this.speed = 1
  }

  move(p, dt, v) {
    const next = this.next
    // Commit the previous response before accepting another attack.
    // Weight all coordinates by light so a new chord cannot teleport it.
    v.set(next, chordLight)
    if (this.power > 0 || next[0] > .0001) {
      const phase = 1 - Math.exp(-this.age / .42)
      const light = this.power * (1 - phase)
      const rise = 1 - Math.exp(-dt / (this.power ? .049 : .24))
      const weight = light - next[0], height = light * this.pitch - next[1]
      const width = light * this.width - next[2], travel = light * phase - next[3]
      const step = Math.max(.0001, Math.abs(weight), Math.abs(height), Math.abs(width), Math.abs(travel))
      const rate = Math.min(rise, dt * 3.8 / step)
      next[0] += rate * weight
      next[1] += rate * height
      next[2] += rate * width
      next[3] += rate * travel
      this.age += dt * this.speed
      // Release the residual once less than 1% of the strike remains,
      // even if another layer keeps the keyboard bus at full level.
      if (phase > .99) this.power = 0
    } else next.fill(0)
    this.listen(p)
  }

  listen(p) {
    if (p.score !== 2 || !p.pulseShare) {
      this.onset = this.bass = -1
      this.power = 0
      return
    }
    if (p.bassPitch) this.bass = p.at
    if (p.keysRange) {
      const lo = p.keysRange & 127, hi = p.keysRange >> 7
      if (p.at - this.onset > fingerWindow) {
        this.onset = p.at
        this.low = lo
        this.high = hi
        this.peak = this.support = 0
      } else {
        this.low = Math.min(this.low, lo)
        this.high = Math.max(this.high, hi)
      }
    }
    if (this.onset < 0) return
    // The first audible finger may precede the body's peak. Gather
    // pressure over the attack, without waiting to show the light.
    const since = p.at - this.onset
    if (since <= .064) {
      this.peak = Math.max(this.peak, p.keys)
      if (Math.abs(this.bass - this.onset) <= fingerWindow) this.support = Math.max(this.support, p.bass)
      if (this.high - this.low >= 3 && this.peak > 0) {
        const span = knee((this.high - this.low) / 14)
        const low = knee(59 * this.support)
        this.power = knee(46 * this.peak) * (.43 + .57 * span) * (.77 + .26 * low)
        this.pitch = knee((this.low + this.high - 116) / 21)
        this.width = .43 * span + .57 * low
        this.age = since
        this.speed = 1
        return
      }
    }
    // Follow the release. A later single key lets the old light recede
    // even if that same bus is already carrying the next phrase.
    if (this.power) {
      const touch = this.high - this.low >= 3 ? bounded(1.42 * p.keys / Math.max(.00001, this.peak)) : 0
      this.speed = .47 + 5.6 * (1 - touch) ** 2
    }
  }
}

// A note pulls the nearest fibres first. Each subsequent section follows
// its neighbour with a little extra drag. Read only the preceding audio
// packet so even at 120 Hz the disturbance cannot precede the sound.
const propagation = [.096, .162, .066, .101]
function carry(p, v, mode, dt) {
  const rate = 1 - Math.exp(-dt / propagation[mode])
  const limit = dt * 3.7
  for (let part = 0; part < 4; part++) {
    let drive = p[7 + part]
    if (part === 3) drive = Math.max(drive, (.62 * p[0] + .38 * p[1]) * p[shares + 2])
    for (let j = wake + part; j < wake + 4 * spans; j += 4) {
      v[j] = p[j] + limit * knee((drive - p[j]) * rate / limit)
      drive = p[j]
    }
  }
}

export class Motion {
  buffer = new Array(128)
  head = 0
  count = 0
  scratch = new Float32Array(channels)
  held = new Float32Array(channels)
  force = new Float32Array(16)
  flex = new Float32Array(20)
  memory = new MusicalMemory()
  parts = new Parts()
  scene = new Scene()
  afterglow = new Float32Array(12)
  highlights = new Highlights()
  chord = new ChordLight()
  score = new ScoreShape()
  register = 0
  // Five integrals outlive every sample in the ring. Accumulate in
  // double precision and round only the values sent to the display.
  progress = new Float64Array(5)
  echo = new Float32Array(2)
  sleepDepth = 0
  speed = 0
  spin = 0
  begin(weights) {
    this.scene.target.set(weights)
    this.held.set(weights, shares)
    this.scratch.set(weights, shares)
  }
  select(path) {
    // Keep pending attacks on the output clock when changing scores.
    this.score.reset(null)
    this.score.filtered.set(path)
    this.held.set(path, offset)
    this.scratch.set(path, offset)
    for (const sample of this.buffer) if (sample) sample.values.set(path, offset)
  }
  clear(held) {
    this.head = this.count = 0
    if (held) this.held.set(held)
    else this.held.fill(0)
    this.echo.set(this.held.subarray(reflections, reflections + 2))
    this.force.fill(0)
    this.highlights.clear(this.held)
    this.chord.clear(this.held)
    this.afterglow.set(this.held.subarray(accents, reflections))
    this.flex.set(this.held.subarray(24, 40))
    this.flex.set(this.held.subarray(48, 52), 16)
    this.memory.clear(held ? this.held : null)
    this.score.reset(held ? this.held : null)
    this.parts.clear(held ? this.held : null)
    this.progress.set(this.held.subarray(4, 6))
    this.progress.set(this.held.subarray(64, 67), 2)
    this.speed = this.spin = 0
    if (!held) this.sleepDepth = 0
    this.register = this.held[13]
    this.scratch.set(this.held)
  }
  push(packet, mode) {
    const { at, kick, bass, voice, air, pan, pluck, keys, strings, soloist,
      pitch, notes, pressure, style, ground } = packet
    let prev = this.count ? this.buffer[(this.head - 1) & 127] : null
    if (prev && (at <= prev.at || at - prev.at > 0.34)) {
      this.clear(prev.values)
      prev = null
    }
    const dt = prev ? at - prev.at : 0.016
    const quiet = mode < 2
    const club = mode === 2
    const p = prev?.values ?? this.held
    const item = (this.buffer[this.head] ??= { at: 0, values: new Float32Array(channels) })
    const v = item.values
    item.at = at
    const q = response[mode]
    // The attack is available immediately for small highlights.
    v[0] = ease(p[0], Math.min(1, kick * 1.32), dt, 0.012, 0.12)
    v[1] = ease(p[1], knee(bass * lowGain[mode]), dt, q, club ? 0.16 : q * 2.4)
    v[2] = ease(p[2], knee(voice * toneGain[mode]), dt, q, club ? 0.23 : q * 2.1)
    v[3] = ease(p[3], knee(air * 198), dt, 0.017, 0.132)
    const energy = knee(1.7 * (v[0] + v[1] + v[2] + v[3]))
    // Sound carries the light along the threads, independently of their shape.
    const velocity = speed[mode] * energy * (0.72 + 0.55 * p[14])
    const rotation = 0.92 * v[0] + 0.28 * v[1] + 0.31 * p[11]
    const nextSpeed = ease(this.speed, velocity, dt, 0.6, 0.6)
    const nextSpin = ease(this.spin, rotation, dt, 0.42, 0.42)
    // Slow only the accumulated motion. Attacks stay on the output
    // clock. Keep the outgoing depth until its mixer share has faded.
    if (mode === 1) this.sleepDepth = p[offset + character + 3]
    const drift = dt * (1 - 0.65 * this.sleepDepth * p[shares + 1])
    this.progress[0] += drift * (nextSpeed + this.speed) * 0.5
    v[4] = this.progress[0]
    this.progress[1] += drift * (nextSpin + this.spin) * 0.5
    v[5] = this.progress[1]
    this.speed = nextSpeed
    this.spin = nextSpin
    v[6] = ease(p[6], pan * v[2], dt, 0.58, 0.58)
    v[7] = ease(p[7], knee(pluck * (club ? 135 : 280)), dt, 0.024, quiet ? 0.32 : 0.17)
    v[8] = ease(p[8], knee(keys * (club ? 61 : 280)), dt, mode === 1 ? 0.14 : 0.038, quiet ? 0.54 : 0.27)
    v[9] = ease(p[9], knee(strings * 108), dt, 0.23, 0.55)
    v[10] = ease(p[10], knee(soloist * 190), dt, 0.062, 0.4)
    const contact = Math.max(0, v[7] - p[7], v[8] - p[8], v[10] - p[10])
    const struck = Math.max(bounded(3.6 * contact), notes && pitch >= 43 ? bounded(0.46 + 0.12 * notes) : 0)
    v[11] = ease(p[11], struck, dt, mode === 1 ? 0.062 : 0.019, club ? 0.29 : 0.61)
    v[12] = ease(p[12], bounded((notes - 1) * 0.28), dt, 0.017, club ? 0.76 : 1.8)
    if (pitch > 0) this.register = bounded((pitch - 33) / 47)
    v[13] = ease(p[13], this.register, dt, 0.51, 0.51)
    v[14] = ease(p[14], pressure, dt, 0.65, 1.12)
    v[15] = ease(p[15], v[0] * 0.95 + v[1] * 0.4, dt, 0.083, 0.255)
    // A selection can precede the next downbeat. Keep the playing
    // style and arrangement at the mixer's actual Pulse level.
    const level = packet.score === 2 ? packet.pulseShare : 0
    const mix = packet.incoming >= 0 ? bounded(packet.cross) : 0
    for (let i = 0; i < 4; i++) {
      const weight = +(style === i) * (1 - mix) + +(packet.incoming === i) * mix
      v[16 + i] = ease(p[16 + i], weight * level, dt, 1.22, 1.22)
      v[20 + i] = ease(p[20 + i], +(ground === i) * level, dt, 1.64, 1.64)
    }
    // Each part of the surface has a permanent register. A new chord
    // loads several folds in place. Integrate the previous force first
    // so interpolation cannot bend a strand before its note sounds.
    const up = 1 - Math.exp(-dt / rise[mode])
    const down = 1 - Math.exp(-dt / relax[mode])
    const decay = Math.exp(-dt / hold[mode])
    const follow = 1 - Math.exp(-dt / (club ? 0.17 : mode === 1 ? 0.35 : 0.24))
    const strength = bounded(0.74 + 0.19 * v[2] + 0.16 * v[7] + 0.12 * v[8])
    for (let i = 0; i < 16; i++) {
      const bend = this.flex[i], drive = this.force[i]
      // The high filaments are lighter and release a little sooner.
      this.flex[i] = bend + (drive - bend) * (drive > bend ? up : down * (0.8 + i / 36))
      v[24 + i] = p[24 + i] + (this.flex[i] - p[24 + i]) * follow
      this.force[i] = (packet.registers & (1 << i)) ? strength : drive * decay
    }
    this.memory.move(packet, mode, dt, p, v)
    // Accumulate the actual movement of each instrumental group.
    // Their relative progress changes the view of the same contour.
    this.progress[2] += drift * 0.128 * knee(p[7] + p[8] + 1.6 * p[10] + 0.3 * p[9])
    v[64] = this.progress[2]
    this.progress[3] += drift * 0.115 * knee(1.5 * p[1] + 0.37 * p[0])
    v[65] = this.progress[3]
    this.progress[4] += drift * 0.166 * knee(2.5 * p[12] + p[9] + 0.65 * p[2])
    v[66] = this.progress[4]
    v[67] = ease(p[67], p[6] + p[45] * p[41], dt, 2.6, 2.6)
    this.parts.move(packet, mode, dt, p, v)
    carry(p, v, mode, dt)
    // Light follows each side of the delay. A slower second envelope
    // bends the same fibres. Queue the target after its audible time.
    const limit = 3.85 * dt
    for (let k = 0; k < 2; k++) {
      const j = reflections + k
      const light = ease(p[j], this.echo[k], dt, 0.077, 0.165)
      v[j] = p[j] + limit * knee((light - p[j]) / limit)
      v[j + 2] = ease(p[j + 2], p[j], dt, 0.26, 0.48)
      this.echo[k] = knee(187 * (k ? packet.echoRight : packet.echoLeft))
    }
    this.chord.move(packet, dt, v)
    const glint = this.highlights.move(packet, dt, v)
    // The shared afterglow stays on the fibres carrying this pitch class.
    // Leave the slower shape and chord memories intact.
    const attack = 1 - Math.exp(-dt / (club ? 0.082 : quiet ? 0.16 : 0.114))
    const release = Math.exp(-dt / (club ? 0.32 : quiet ? 0.92 : 0.59))
    for (let i = 0; i < 12; i++) {
      const prev = p[accents + i]
      v[accents + i] = prev + (this.afterglow[i] - prev) * attack
      const hit = packet.tones & (1 << ((i * 7) % 12))
      this.afterglow[i] = hit ? glint : this.afterglow[i] * release
    }
    this.scene.move(packet, dt, p, v)
    this.score.move(packet, mode, dt, p, v)
    // Fast attacks remain available for light. The material follows
    // the same attacks with inertia, independent of display refresh.
    const load = 1 - Math.exp(-dt / (club ? 0.21 : mode === 1 ? 0.48 : 0.32))
    for (let i = 0; i < 4; i++) {
      this.flex[16 + i] += (v[contacts[i]] - this.flex[16 + i]) * load
      v[48 + i] = p[48 + i] + (this.flex[16 + i] - p[48 + i]) * follow
    }
    this.head = (this.head + 1) & 127
    this.count = Math.min(this.count + 1, 128)
  }
  pending(seconds) {
    return this.count > 0 && seconds < this.buffer[(this.head - 1) & 127].at
  }
  at(seconds) {
    if (!this.count) return this.scratch
    let newer = null
    for (let i = 1; i <= this.count; i++) {
      const item = this.buffer[(this.head - i) & 127]
      if (item.at <= seconds) {
        if (!newer) return item.values
        // Monotone cubic interpolation at the audible instant. No extra
        // buffer delay: at the edges use the slope of the known interval.
        const span = newer.at - item.at
        const k = (seconds - item.at) / span
        const before = i < this.count && this.buffer[(this.head - i - 1) & 127]
        const after = i > 2 && this.buffer[(this.head - i + 2) & 127]
        const left = before && span / (item.at - before.at)
        const right = after && span / (after.at - newer.at)
        for (let j = 0; j < channels; j++) {
          const a = item.values[j], b = newer.values[j], d = b - a
          const m = before ? tangent((a - before.values[j]) * left, d) : d
          // Inertia carries these targets one packet past a note.
          // Reading another sample for the exit slope would let that
          // note bend the tail just before it was played.
          const held = (j >= 24 && j < 40) || (j >= 44 && j < 48) ||
            (j >= 52 && j < 64) || (j >= 68 && j < reflections) || (j >= sheen && j < chordLight)
          const n = !held && after ? tangent(d, (after.values[j] - b) * right) : d
          this.scratch[j] = a + k * d + k * (1 - k) * ((1 - k) * (m - d) - k * (n - d))
        }
        return this.scratch
      }
      newer = item
    }
    return this.held
  }
}
