import { readFileSync, statSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { sceneOf, scenes, maxBytes } from '../web/modes.js'
import { offline, profile } from '../tests/offline.js'
import { partOrder, atHour } from '../web/profile.js'
import { traceReader } from '../web/trace.js'
const [out, selection = '0', length = '32', seed = '782357'] = process.argv.slice(2)
if (!out || !out.endsWith('.wav') || !(+length >= 1 && +length <= 720))
  throw Error('node scripts/render.mjs path.wav 012 90 782357')
const start = Number(process.env.FROM_SECONDS ?? 0)
if (!(start >= 0 && start <= 10800)) throw Error('FROM_SECONDS must be in 0..10800')
function sequence(input) {
  if (/^[0123]{1,8}$/.test(input)) return Array.from(input, Number)
  if (!input.endsWith('.forma.json') || resolve(input) === resolve(out))
    throw Error('Use mode numbers or one .forma.json file')
  const info = statSync(input)
  if (!info.isFile() || info.size > maxBytes) throw Error('Invalid mode file size')
  const scene = sceneOf(JSON.parse(readFileSync(input, 'utf8')))
  // One temporary record in the same catalogue used by profile().
  return [scenes.push(scene) - 1]
}
const plan = sequence(selection)
if (start && plan.length !== 1) throw Error('FROM_SECONDS needs one score')
// Keep the full lineup when isolating parts of a performance.
const ids = process.env.LAYERS?.split(',').map(Number) ?? partOrder
if (!ids.every((id) => partOrder.includes(id))) throw Error('Unknown layer ID')
if (!Number.isSafeInteger(+seed) || +seed < 0 || +seed > 0xffffffff)
  throw Error('Seed must be a Uint32')
const rate = 48000
const skip = Math.round(rate * start)
const n = Math.round(rate * length)
const buffer = Buffer.alloc(44 + 4 * n)
let offset = 0
function text(v) {
  offset += buffer.write(v, offset)
}
function u16(v) {
  offset = buffer.writeUInt16LE(v, offset)
}
function u32(v) {
  offset = buffer.writeUInt32LE(v, offset)
}
text('RIFF')
u32(buffer.length - 8)
text('WAVEfmt ')
u32(16)
u16(1)
u16(2)
u32(rate)
u32(rate * 4)
u16(4)
u16(16)
text('data')
u32(4 * n)
const clock =
  process.env.HOUR === undefined ? { sky: 0, habitat: -1 } : atHour(Number(process.env.HOUR))
const nature = process.env.NATURE === 'off' || process.env.LAYERS ? -2 : clock.habitat
function controls(slot) {
  const settings = profile(slot, process.env.FIXED_LIGHT === '1' ? 0 : clock.sky, nature)
  for (const id of partOrder) if (!ids.includes(id)) settings[2 + id] = 0
  for (const [env, index] of Object.entries({ SPACE: 4, WIDTH: 13, HALO: 14, DEPTH: 15 })) {
    if (process.env[env] === undefined) continue
    const value = Number(process.env[env])
    if (!(value >= 0 && value <= 1)) throw Error(env + ' needs a value in 0..1')
    settings[index] = value
  }
  return settings
}
const settings = controls(plan[0])
const { send, run, left, right, node } = offline({
  mode: plan[0],
  settings,
  seed: +seed,
  dry: process.env.DRY === '1',
})
// A listening comparison needs the attacks of the *same* performance.
// Decoding the current snapshot never requests a forecast or a second pass.
const ensemble = process.env.ENSEMBLE === '1' ? [] : null
const reader = ensemble || process.env.NOTES === '1' ? traceReader({ exports: node.dsp }) : null
const header = [
  'time',
  'bar',
  'step',
  'row',
  'instrument',
  'pitch',
  'seconds',
  'delay',
  'voice',
  'level',
]
const notes = reader ? [header.join('\t')] : null
let slot = 0,
  max = 0,
  sum = 0
const time = performance.now()
for (let k = -skip; k < n; k += 128) {
  if (k >= (n * (slot + 1)) / plan.length) send('params', controls(plan[++slot]))
  run()
  if (reader && node.dsp.score_step()) {
    const dsp = node.dsp
    const data = new Float32Array(dsp.memory.buffer, dsp.trace_snapshot(0), reader.stride)
    const s = reader.decode(data, 0, rate)
    if (s) {
      if (s.rejected) throw Error('Voice pool exhausted at bar ' + s.bar)
      const time = (k + s.offset) / rate
      if (ensemble && time >= 0 && time < +length) {
        // Retain the actual clock and still-sounding pitches even when
        // there is no attack to write to the TSV. Both use zero-based steps.
        const frame = { time, bar: s.bar, step: s.step, mode: s.mode, chord: s.chord }
        if (s.mode < 2) frame.pedal = s.pedal
        if (s.mode === 2 && (s.ground || s.ground_other || s.ground_low || s.figure_return || s.comping)) {
          frame.ground = [s.ground_low, s.ground, s.ground_other]
          frame.part = [s.bass, s.harmony, s.figure, s.bow]
          if (s.comping) frame.comping = [s.comping, s.grip_lead]
          if (s.figure_delay && s.figure & (1 << s.step)) frame.send = s.figure_delay
          if (s.figure_return) frame.echo = [s.figure_origin - 1, s.figure_pitch, s.figure_return]
        }
        if (s.held_a) frame.held = [s.held_a, s.held_b, s.held_c].filter(Boolean)
        if (s.line_pitch) frame.line = [s.bar - s.line_prior, s.line_at - 1, s.line_pitch, s.line_seconds]
        if (s.reply_target === s.step + 1) frame.inside = [s.reply_from - 1, s.reply_key, s.reply_low, s.reply_next]
        if (s.occupied_figure & (1 << s.step)) frame.blocked = true
        ensemble.push(frame)
      }
      for (const v of s.notes) {
        const at = time + v.delay
        if (at >= 0 && at < +length)
          notes.push(
            [
              time,
              s.bar,
              s.step,
              v.row,
              v.instrument,
              v.note,
              v.seconds,
              v.delay,
              v.voice,
              v.level,
            ].join('\t'),
          )
      }
    }
  }
  if (k + 128 <= 0) continue
  for (let i = Math.max(0, -k); i < Math.min(n - k, 128); i++) {
    const l = left[i],
      r = right[i],
      fade = Math.min(1, (n - k - i) / (rate * 1.6))
    if (!Number.isFinite(l + r)) throw Error('Non-finite')
    max = Math.max(max, Math.abs(l), Math.abs(r))
    sum += l * l + r * r
    offset = buffer.writeInt16LE(Math.round(l * fade * 32767), offset)
    offset = buffer.writeInt16LE(Math.round(r * fade * 32767), offset)
  }
}
console.log({
  plan: selection,
  start,
  max,
  rms: Math.sqrt(sum / (2 * n)),
  realtime: +(((+length + start) * 1000) / (performance.now() - time)).toFixed(1),
  bytes: node.dsp.memory.buffer.byteLength,
})
if (offset !== buffer.length) throw Error('Incomplete render')
writeFileSync(out, buffer)
if (reader) writeFileSync(out.slice(0, -4) + '.tsv', notes.join('\n') + '\n')
if (ensemble) writeFileSync(out.slice(0, -4) + '.ensemble.json', JSON.stringify(ensemble) + '\n')
