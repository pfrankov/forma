// A dedicated instance per session. All timing here is measured in rendered
// frames, including the sleep fade and pause. No wall-clock callbacks.
class FormaProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions: { module, seed, params, volume, seconds, solo, dry, watch } }) {
    super()
    this.dsp = new WebAssembly.Instance(module).exports
    const count = this.dsp.parameter_count()
    if (params.length !== count) throw Error('Unexpected number of DSP controls')
    this.config = new Float32Array(this.dsp.memory.buffer, this.dsp.parameters(), count)
    this.config.set(params)
    const ptr = this.dsp.init(sampleRate, seed)
    // init may grow linear memory. Cache views only after the allocation.
    this.config = new Float32Array(this.dsp.memory.buffer, this.dsp.parameters(), count)
    this.dsp.solo(solo ?? 0)
    this.dsp.compare(dry ? 1 : 0)
    this.output = new Float32Array(this.dsp.memory.buffer, ptr, 256)
    this.levels = new Float32Array(this.dsp.memory.buffer, this.dsp.meter(), 48)
    this.sheetOpen = false
    this.tracing = false
    this.dirty = false
    this.nextRevision=0
    this.watch(watch)
    this.elapsed = 0
    this.next = 0
    this.gain = 0
    this.tail = 1
    this.volume = volume
    this.smooth = 1 - Math.exp(-1 / (sampleRate * 0.024))
    this.ramp = Math.ceil(sampleRate * 0.12)
    this.gate = 0
    this.pausing = false
    this.silent = false
    this.timer(seconds)
    // Prime exactly one quantum while the node is being constructed. This
    // also runs any lazy compilation of the first attack before process().
    // Keep it in the existing planar buffer, including for short callbacks.
    this.primed = Math.min(128, this.remaining)
    this.dsp.render(this.primed)
    this.port.onmessage = ({ data }) => {
      switch (data.type) {
        case 'watch':
          this.watch(data.value)
          break
        case 'trace':
          this.tracing = !!data.value
          this.dsp.trace_watch(+this.tracing)
          if (this.tracing) this.trace(-1, true)
          break
        case 'sheet':
          this.sheetOpen = data.value
          if (this.sheetOpen) this.measure(-1, true)
          break
        case 'params':
          this.config.set(data.value)
          this.dsp.change()
          this.dirty = true
          break
        case 'solo':
          this.dsp.solo(data.value ?? 0)
          break
        case 'dry':
          this.dsp.compare(data.value ? 1 : 0)
          break
        case 'volume':
          this.volume = data.value
          break
        case 'timer':
          this.timer(data.value)
          break
        case 'vary':
          this.dsp.vary(data.value)
          this.dirty = true
          break
        case 'pause':
          this.pausing = true
          break
        case 'play':
          this.pausing = false
          this.silent = false
          break
      }
    }
    this.port.postMessage({ type: 'ready' })
  }
  watch(enabled) {
    if (this.watching === !!enabled) return
    this.watching = !!enabled
    this.dsp.watch(this.watching ? 1 : 0)
    this.lastMeter = 0
  }
  meter(frame) {
    if (frame - this.lastMeter < sampleRate / 72) return
    this.dsp.meter()
    const a = this.levels
    const amp = (this.gate / this.ramp) * this.tail * Math.min(1, this.gain * 8)
    this.port.postMessage({
      type: 'meter',
      at: frame / sampleRate,
      echoLeft: amp * a[39],
      echoRight: amp * a[40],
      bowPoint: a[41],
      bowLight: a[42],
      bowRing: a[43],
      settled: a[44],
      chordLow: a[45],
      chordMiddle: a[46],
      chordHigh: a[47],
      kick: amp * a[0],
      bass: amp * a[1],
      voice: amp * a[2],
      air: amp * a[3],
      pan: a[4],
      pluck: amp * a[5],
      keys: amp * a[6],
      strings: amp * a[7],
      soloist: amp * a[8],
      pitch: amp ? a[9] : 0,
      notes: amp ? a[10] : 0,
      registers: amp ? a[11] : 0,
      pressure: a[12],
      style: a[13],
      ground: a[14],
      incoming: a[15] - 1,
      cross: a[16],
      bpm: a[17],
      tones: amp ? a[18] : 0,
      bassPitch: amp ? a[19] : 0,
      call: a[20],
      answer: a[21],
      chords: a[22],
      rhythmA: a[23],
      rhythmB: a[24],
      nextCall: a[25],
      nextAnswer: a[26],
      nextChords: a[27],
      nextRhythmA: a[28],
      nextRhythmB: a[29],
      score: a[30],
      pluckRange: amp ? a[31] : 0,
      keysRange: amp ? a[32] : 0,
      stringsRange: amp ? a[33] : 0,
      soloistRange: amp ? a[34] : 0,
      stillShare: a[35],
      sleepShare: a[36],
      pulseShare: a[37],
      neonShare: a[38],
    })
    this.lastMeter = frame
  }
  // Read only while the score is open. Frames use the same output
  // timeline as the strands. Send nine masks just once per bar.
  measure(frame, opening) {
    const position = this.dsp.pulse_position()
    if (!position) return
    const step = position & 15
    const rows =
      opening || step === 0
        ? [
            this.dsp.pulse_grid(0),
            this.dsp.pulse_grid(1),
            this.dsp.pulse_grid(2),
            this.dsp.pulse_grid(3),
            this.dsp.pulse_grid(4),
            this.dsp.pulse_grid(5),
            this.dsp.pulse_grid(6),
            this.dsp.pulse_grid(7),
            this.dsp.pulse_grid(8),
          ]
        : null
    const grounds = rows ? this.dsp.pulse_grounds() : 0
    this.port.postMessage({
      type: 'sheet',
      bar: position >>> 4,
      step,
      rows,
      grounds,
      at: frame / sampleRate,
    })
  }
  // One full window on opening, then only the newly performed step.
  // Recompute the next bar on a downbeat or a change of controls.
  trace(frame, opening,revision=false) {
    const dsp = this.dsp
    const position = dsp.trace_position()
    if (!position) return
    const step = position & 15
    const full = opening || revision || this.dirty || step === 0
    this.dirty = false
    const at = opening ? -1 : (frame + (revision?0:((position >> 4) & 127))) / sampleRate
    const length = opening ? 48 : full ? 32 : 1
    const start = dsp.trace_snapshot(+full)
    const values = new Float32Array(dsp.memory.buffer, start, length * dsp.trace_stride()).slice()
    this.port.postMessage({ type: 'trace', at, revision, step, values, rate: sampleRate }, [values.buffer])
  }
  timer(seconds) {
    this.remaining = seconds ? Math.round(seconds * sampleRate) : Infinity
    this.fade = Math.min(20 * sampleRate, this.remaining / 3)
  }
  report(type) {
    this.port.postMessage({
      type,
      time: this.elapsed / sampleRate,
      remaining: this.remaining / sampleRate,
      bpm: this.dsp.tempo(),
      group: this.dsp.group(),
      track: this.dsp.track(),
      ground: this.dsp.pulse_grounds() & 3,
    })
  }
  process(_, outputs) {
    const l = outputs[0][0],
      r = outputs[0][1]
    if (this.silent) {
      l.fill(0)
      r.fill(0)
      return true
    }
    // Publish a changed score before the next onset. Coalesce bursts
    // of edits. A revision replaces the forecast, never an audio event.
    if (this.tracing && this.dirty && currentFrame>=this.nextRevision){
       this.trace(currentFrame,false,true)
       this.nextRevision=currentFrame+Math.ceil(sampleRate/16)
    }
    let at = 0
    while (at < l.length) {
      const primed = this.elapsed < this.primed
      const offset = primed ? this.elapsed : 0
      const count = Math.min(
        primed ? this.primed - offset : 128,
        l.length - at,
        this.remaining,
        this.pausing ? this.gate : Infinity,
      )
      if (count > 0 && !primed) {
        this.dsp.render(count)
        if (this.sheetOpen && this.dsp.score_step()) this.measure(currentFrame + at, false)
        if (this.tracing && this.dsp.score_step()) this.trace(currentFrame + at, false)
      }
      for (let i = 0; i < count; i++) {
        this.gate = Math.min(this.ramp, this.gate + (this.pausing ? -1 : 1))
        this.remaining--
        const end = Math.min(1, this.remaining / this.fade)
        const envelope = this.gate / this.ramp
        this.gain += (this.volume - this.gain) * this.smooth
        const fade = end * end * (3 - 2 * end)
        // If a fading timer is cancelled, recover gently instead of jumping.
        this.tail = fade < this.tail ? fade : this.tail + (fade - this.tail) * this.smooth * 0.1
        const amp = this.gain * envelope * envelope * (3 - 2 * envelope) * this.tail
        l[at] = this.output[offset + i] * amp
        r[at++] = this.output[128 + offset + i] * amp
      }
      this.elapsed += count
      if (this.remaining <= 0 || (this.pausing && this.gate === 0)) {
        l.fill(0, at)
        r.fill(0, at)
      }
      if (this.remaining <= 0) {
        this.report('end')
        return false
      }
      if (this.pausing && this.gate === 0) {
        this.silent = true
        this.report('paused')
        return true
      }
    }
    if (this.watching) this.meter(currentFrame + l.length)
    if (this.elapsed >= this.next) {
      this.report('progress')
      this.next = this.elapsed + sampleRate / 2
    }
    return true
  }
}
registerProcessor('forma', FormaProcessor)
