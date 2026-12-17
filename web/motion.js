// A bounded, time-stamped history of envelopes. Drawing always reads the
// audio clock, so a slow frame does not start a queue of overdue beats.
const ease = (a, b, dt, up, down) => a + (b - a) * (1 - Math.exp(-dt / (b > a ? up : down)))
const knee = (x) => x / Math.sqrt(1 + x * x)
export class Motion {
  buffer = new Array(128)
  head = 0
  count = 0
  scratch = new Float32Array(8)
  clear(held) {
    this.head = this.count = 0
    if (held) this.scratch.set(held)
    else this.scratch.fill(0)
  }
  push({ at, kick, bass, voice, air, pan, pluck }, mode) {
    let prev = this.count ? this.buffer[(this.head - 1) & 127] : null
    if (prev && (at <= prev.at || at - prev.at > 0.34)) {
      this.clear(prev.values)
      prev = null
    }
    const dt = prev ? at - prev.at : 0.016
    const quiet = mode !== 2
    const q = mode === 3 ? 0.39 : quiet ? (mode === 0 ? 0.24 : 0.53) : 0.032
    const p = prev?.values ?? this.scratch
    const item = (this.buffer[this.head] ??= { at: 0, values: new Float32Array(8), impulse: 0 })
    const v = item.values
    item.at = at
    item.impulse = kick
    // [kick, bass, pitched voices, contacts, slow travel, wave angle,
    // stereo centre, voice articulation]. Silence has no advancing phase.
    const strike = kick - (prev?.impulse ?? 0) > 0.125
    v[0] = ease(p[0], Math.min(1, kick * 1.18), dt, 0.011, 0.108)
    v[1] = ease(
      p[1],
      knee(bass * (mode === 3 ? 43 : quiet ? 148 : 53)),
      dt,
      q,
      quiet ? q * 2 : 0.126,
    )
    v[2] = ease(
      p[2],
      knee(voice * (mode === 3 ? 54 : quiet ? 125 : 42)),
      dt,
      q * 1.08,
      quiet ? q * 2 : 0.216,
    )
    v[3] = ease(p[3], knee(air * 116), dt, 0.014, 0.088)
    v[4] =
      p[4] + dt * [0.29, 0.145, 0.92, 0.22][mode] * Math.min(1, 2.4 * (v[0] + v[1] + v[2] + v[3]))
    v[5] = p[5] + (strike ? 0.2 : 0) + dt * (5.17 * v[0] + 0.41 * v[1])
    v[6] = ease(p[6], pan * v[2], dt, q * 2, q * 2)
    // A plucked note bends individual strands while the contour keeps
    // following the held chord. Keep the kick and contact channels silent.
    const pick = mode === 3 ? knee(pluck * 145) : mode === 2 ? knee(pluck * 108) : 0
    const attack = Math.min(1, Math.max(0, v[2] - p[2]) * 4.6)
    v[7] = ease(
      p[7],
      Math.max(attack, pick),
      dt,
      mode === 3 ? 0.048 : 0.016,
      mode === 3 ? 0.29 : 0.17,
    )
    this.head = (this.head + 1) & 127
    this.count = Math.min(this.count + 1, 128)
  }
  at(seconds) {
    if (!this.count) return this.scratch
    let newer = null
    for (let i = 1; i <= this.count; i++) {
      const item = this.buffer[(this.head - i) & 127]
      if (item.at <= seconds) {
        if (!newer) return item.values
        const k = (seconds - item.at) / (newer.at - item.at)
        for (let j = 0; j < 8; j++)
          this.scratch[j] = item.values[j] + (newer.values[j] - item.values[j]) * k
        return this.scratch
      }
      newer = item
    }
    this.scratch.fill(0)
    return this.scratch
  }
}
