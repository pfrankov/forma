// Includes the entire longest Pulse record and its outgoing downbeat.
export const scoreHorizon = 256
// The layout and the actual names of PCM zones are exported by the same
// module which plays them. No second table of byte offsets in JavaScript.
export function traceReader(instance) {
  const dsp = instance.exports
  const read = (g) => {
    const bytes = new Uint8Array(dsp.memory.buffer, dsp.trace_fields(g), dsp.trace_length(g))
    return new TextDecoder().decode(bytes).split(/,\s*/)
  }
  const files = read(7)
  let end = 0
  const field = (i) => {
    const columns = read(i)
    const length = dsp.trace_count(i)
    const start = end
    end += length * columns.length
    return (values, offset, index = 0) => {
      const data = {}
      let cursor = offset + start + columns.length * index
      for (const name of columns) data[name] = values[cursor++]
      return data
    }
  }
  const [header, note, source, rank, channel, voicing, progression] = [0, 1, 2, 3, 4, 5, 6].map(
    field,
  )
  const chapter = field(8)
  const theme = field(9)
  const chapterCount = dsp.trace_count(8)
  const themeCount = dsp.trace_count(9)
  const stride = dsp.trace_stride()
  const nPeaks = dsp.trace_count(7)
  const roads = dsp.trace_count(6)
  const nRanks = dsp.trace_count(3)
  const nChannels = dsp.trace_count(4)
  if (stride !== end + 2 * nPeaks) throw Error('Trace layout mismatch')
  function decode(values, offset, rate) {
    const head = header(values, offset)
    if (!head.bar) return
    const rows = (count, get) => Array.from({ length: count }, (_, i) => get(values, offset, i))
    const layers = rows(head.voices, source)
    for (const s of layers) s.file = s.model ? null : files[s.index]
    const peaks = head.peak_frames
      ? Array.from({ length: nPeaks }, (_, i) => {
          const pos = offset + end + 2 * i
          return [values[pos], values[pos + 1]]
        })
      : null
    return {
      ...head,
      rate,
      seed: head.seed_high * 65536 + head.seed_low,
      notes: rows(head.events, note),
      layers,
      peaks,
      choices: rows(nRanks, rank).filter((r) => r.count > 0),
      channels: head.actual ? rows(nChannels, channel) : null,
      movement: head.step === 0 ? rows(chapterCount, chapter).filter((r) => r.role > 0) : null,
      motifLine: head.step === 0 ? rows(themeCount, theme).map((n) => n.pitch) : null,
      road: head.step === 0 ? rows(roads, progression).filter((x) => x.span) : null,
      voicing: voicing(values, offset),
    }
  }
  return { stride, decode }
}

// Maps are snapshotted shallowly. Incoming steps replace a bar, never
// mutate an array, note or meter visible in a frozen inspector.
export class Timeline {
  constructor(reader, preview = false) {
    this.reader = reader
    this.preview = preview
    this.bars = new Map()
    this.head = null
    this.archive = new Map()
    this.take = null
  }
  accept({ values, step, rate }) {
    const { stride, decode } = this.reader
    const count = values.length / stride
    if (![1, 32, 48].includes(count)) throw Error('Unexpected score window')
    let head
    const changed = new Map()
    for (let i = 0; i < count; i++) {
      const slot = decode(values, i * stride, rate)
      if (!slot) continue
      if (i === (count === 1 ? 0 : step)) head = slot
      if (!changed.has(slot.bar)) {
        const prev = this.bars.get(slot.bar)
        changed.set(slot.bar, prev ? prev.slice() : Array(16))
      }
      changed.get(slot.bar)[slot.step] = slot
    }
    if (!head?.actual) throw Error('Missing clock')
    for (const [bar, slots] of changed) this.bars.set(bar, slots)
    this.head = head
    // Store finished bars as immutable packed score data. Keep only a
    // small decoded window for the grid. A live control revision may
    // replace a forecast, never an earlier performed onset.
    const size = stride * 16
    if (count >= 32) this.take = values.slice(0, size)
    else if (this.take) this.take.set(values, head.step * stride)
    const remember = (bar, raw) => {
      const slots = this.bars.get(bar)
      if (!slots?.[0] || !slots[15]?.actual || this.archive.has(bar) || !raw) return
      this.archive.set(bar, { raw, rate, first: slots[0] })
    }
    if (count === 48 && head.bar > 1 && !this.archive.has(head.bar - 1))
      remember(head.bar - 1, values.slice(2 * size))
    if (head.step === 15) {
      remember(head.bar, this.take)
      this.take = null
    }
    for (const bar of this.archive.keys())
      if (bar < head.bar - scoreHorizon + 1 || bar > head.bar) this.archive.delete(bar)
    for (const key of this.bars.keys()) {
      if (key < head.bar - (this.preview ? 15 : 7) || key > head.bar + 1) this.bars.delete(key)
    }
    return head
  }
  freeze() {
    return {
      head: this.head,
      bars: new Map(this.bars),
      archive: new Map(this.archive),
      reader: this.reader,
      preview: this.preview,
    }
  }
}

export function barStart(view, n) {
  return view.bars.get(n)?.[0] ?? view.archive?.get(n)?.first
}
// A small read-only neighbourhood for looking at an old decision. Its
// clock stays put and its source is the original packet, never a new run.
export function around(view, n) {
  if (!barStart(view, n)) return
  if (view.bars.has(n) && (view.bars.has(n - 1) || !view.archive?.has(n - 1))) return view
  const bars = new Map()
  for (let i = Math.max(1, n - 4); i <= n + 1; i++) {
    const packed = view.archive.get(i)
    if (view.bars.has(i)) bars.set(i, view.bars.get(i))
    else if (packed)
      bars.set(
        i,
        Array.from({ length: 16 }, (_, j) =>
          view.reader.decode(packed.raw, j * view.reader.stride, packed.rate),
        ),
      )
  }
  return {
    bars,
    preview: view.preview,
    head: view.head,
    archive: view.archive,
    reader: view.reader,
  }
}

export const indexOf = (slot) => (slot.bar - 1) * 16 + slot.step
export const atIndex = (view, index) => view.bars.get(Math.floor(index / 16) + 1)?.[index % 16]
export function nextAttack(view, slot, direction = 1, row) {
  const pos = indexOf(slot)
  for (let j = 1; j <= view.bars.size * 16; j++) {
    const hit = atIndex(view, pos + j * direction)
    if (!hit) break
    if (hit.notes.some((n) => row == null || n.row === row)) return hit
  }
}
export function nextDecision(view) {
  const head = view.preview ? view.bars.get(Math.min(...view.bars.keys()))[0] : view.head
  const start = indexOf(head)
  let nearest
  for (let i = start + 1; i < start + 32; i++) {
    const step = atIndex(view, i)
    if (!step) break
    if (view.preview && step.bar !== head.bar) break
    const note = step.notes.find((n) => n.note)
    if (note) return step
    if (step.notes.length && !nearest) nearest = step
  }
  return nearest ?? head
}
