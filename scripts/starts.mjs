// Offline simulation of reloads with deterministic entropy. No browser
// profile, audio output, disk writes or network are involved.
import { readFileSync } from 'node:fs'
import { Starts } from '../web/starts.js'
import { offline, profile } from '../tests/offline.js'
import { traceReader, Timeline } from '../web/trace.js'

const [modeInput = '2', countInput = '8', initial = '1816227'] = process.argv.slice(2)
const count = Number(countInput)
let entropy = Number(initial)
if (
  !/^[0-3]$/.test(modeInput) ||
  !(Number.isInteger(count) && count >= 1 && count <= 80) ||
  !(Number.isInteger(entropy) && entropy >= 0 && entropy <= 0xffffffff)
) {
  throw Error('node scripts/starts.mjs <0..3> <1..80> [0..4294967295]')
}
const mode = Number(modeInput)
const settings = profile(mode)
const module = new WebAssembly.Module(
  readFileSync(
    new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
  ),
)
const instance = await WebAssembly.instantiate(module)
const reader = traceReader(instance)
const storage = new Map()
globalThis.localStorage = {
  getItem: (k) => storage.get(k) ?? null,
  setItem: (k, value) => storage.set(k, value),
}
const results = []
for (let index = 0; index < count; index++) {
  entropy = (Math.imul(entropy, 1664525) + 1013904223) >>> 0
  const newPage = new Starts()
  const seed = newPage.prepare(instance, settings, entropy, false)
  const tape = new Timeline(reader)
  const session = offline({
    seed,
    settings,
    report(packet) {
      if (packet.type === 'ready') newPage.played()
      if (packet.type === 'trace') tape.accept(packet)
    },
  })
  session.send('trace', true)
  const s = tape.head
  if (s.seed !== seed || !storage.size) throw Error('Start did not reach the live score')
  results.push({
    seed,
    bpm: s.bpm,
    entry: s.entrance,
    root: s.root,
    ...(mode === 2
      ? {
          style: s.style,
          patch: s.main_patch,
          bass: s.low_patch,
          kit: s.kit,
          firstKick: s.first_kick,
          houseFeel: s.house_feel,
          subject: s.subject,
        }
      : { tone: s.tone }),
  })
}
console.log(JSON.stringify(results, null, 2))
