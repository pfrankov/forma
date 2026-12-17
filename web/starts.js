// One reservation shared by the silent inspector and the player. A preview,
// a failed start and a resume never enter the history. Four recent openings
// and (for Pulse) one per style plus the set of heard lead/entrance
// combinations and seven older instruments. One word stores the families
// of the last two ensembles. No audio, clocks or session identifiers.
const key = (mode) => 'forma.openings.' + mode
const word = (n) => Number.isInteger(n) && n >= 0 && n <= 0xffffffff

export function leadOf(code) {
  const family = (code >> 2) & 3
  return family === 1 || family === 2 ? 16 + ((code >>> 8) & 7) : (code >>> 8) & 15
}

// Six 32-bit words pack 22 leads × 8 entrances. Complete a cycle for
// one instrument without clearing the others. Keep its last mark.
function remember(list, code) {
  const lead = leadOf(code)
  const index = 8 + (lead >>> 2)
  const shift = (lead & 3) * 8
  const mark = 1 << (shift + ((code >>> 4) & 7))
  const all = 255 << shift
  const next = list[index] | mark
  list[index] = ((next & all) === all ? (next & ~all) | mark : next) >>> 0
}

function read(text, pulse) {
  if (!text || text.length > 177) return
  const list = JSON.parse(text)
  if (!Array.isArray(list) || !list.every(word)) return
  if (pulse ? ![8, 12, 13, 14, 15, 16].includes(list.length) : ![4, 5].includes(list.length)) return
  for (let i = 0; i < (pulse ? 8 : 4); i++) {
    const n = list[i]
    if (!n) continue
    if (n < 0x80000000 || (pulse && n & 128)) return
    if (pulse && leadOf(n) >= 22) return
    if (i >= 4 && (n & 3) !== i - 4) return
  }
  if (pulse && list.length < 15) {
    // Transfer the four stored masks, optional seven older nibbles and
    // previous cast once. No new voices were played before this edition.
    const cast = list[13] ?? 0
    const past = list[12] ?? 0
    if (past >>> 28 > 7) return
    let older = 0
    for (let i = (past >>> 28) - 1; i >= 0; i--)
      older = older * 23 + ((past >>> (4 * i)) & 15) + 1
    const history = list.slice(0, 12)
    if (history.length === 8) history.push(0, 0, 0, 0)
    history.push(0, 0, older, cast)
    if (list.length === 8)
      for (const code of list) if (code) remember(history, code)
    return history.at(-1) <= 0xffffff ? history : undefined
  }
  if (pulse && list.length === 15) {
    // Migrate the seven chronological digits without losing the
    // masks, brass registrations, unused slots or the previous cast.
    const past = list[13]
    if (past >= 21 ** 7) return
    let older = 0
    for (let i = 6; i >= 0; i--)
      older = older * 23 + (Math.floor(past / 21 ** i) % 21)
    list.splice(13, 1, 0, older)
  }
  if (pulse && (list[13] > 0xffff || list[14] >= 23 ** 7)) return
  if (!pulse && list.length === 4) list.push(0)
  if (list.at(-1) > 0xffffff) return
  return list
}

export class Starts {
  #memory = new Map()
  #pending
  #private = new Set()
  #read(mode) {
    if (this.#private.has(mode)) return this.#memory.get(mode)
    try {
      const list = read(localStorage.getItem(key(mode)), mode === 2)
      if (list) return list
    } catch {
      // Settings and the current session still work if storage is blocked.
    }
    return new Array(mode === 2 ? 16 : 5).fill(0)
  }
  clear() {
    this.#pending = undefined
  }
  prepare(instance, params, seed, pinned) {
    if (pinned) {
      this.clear()
      return seed
    }
    const mode = params[0]
    const plan = [...params.slice(55, 59), params.at(-1)].join(',')
    const item = this.#pending
    if (item && item.mode === mode && item.plan === plan && item.seed === seed) return seed
    const scores = this.#read(mode)
    const dsp = instance.exports
    new Float32Array(dsp.memory.buffer, dsp.parameters(), dsp.parameter_count()).set(params)
    const chosen = dsp.choose_start(seed, scores.at(-1), ...scores.slice(0, -1)) >>> 0
    const traits = dsp.start_traits(chosen) >>> 0
    this.#pending = { mode, plan, seed: chosen, traits, cast: dsp.opening_cast(chosen) }
    return chosen
  }
  played() {
    if (!this.#pending) return
    const { mode, traits, cast } = this.#pending
    this.clear()
    const list = this.#read(mode).slice()
    if (mode === 2 && list[3]) {
      // Seven base-23 digits. A zero digit is empty, 1–22 are the
      // actual registrations, including two picked instruments.
      list[14] = (list[14] % (23 ** 6)) * 23 + leadOf(list[3]) + 1
    }
    list.copyWithin(1, 0, 3)
    list[0] = traits
    if (mode === 2) {
      list[4 + (traits & 3)] = traits
      remember(list, traits)
    }
    list[list.length - 1] = ((list.at(-1) & 0xfff) << 12) | cast
    this.#memory.set(mode, list)
    try {
      localStorage.setItem(key(mode), JSON.stringify(list))
    } catch {
      this.#private.add(mode)
    }
  }
}
