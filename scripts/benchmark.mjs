import assert from 'node:assert/strict'
import { offline, profile, compileMs } from '../tests/offline.js'

const seconds = Number(process.argv[2] || 180)
assert(Number.isInteger(seconds) && seconds >= 6 && seconds <= 10800)
const rate = Number(process.argv[3] || 48000)
assert([44100, 48000, 88200, 96000, 192000].includes(rate))
const requestedMode = process.argv[4]
if (requestedMode !== undefined) assert(/^[0-3]$/.test(requestedMode))
const mode = requestedMode === undefined ? 0 : Number(requestedMode)
const seed = Number(process.argv[5] ?? 425633)
assert(Number.isSafeInteger(seed) && seed >= 0 && seed <= 0xffffffff)
const budget = 128e6 / rate
// Revisit a specific quantum without printing from the render loop.
const reference = process.env.INSPECT_SECONDS
const inspect =
  reference === undefined ? -1 : 128 * Math.floor((Number(reference) * rate) / 128 + 1e-7)
if (reference !== undefined)
  assert(
    reference.trim() &&
      Number(reference) >= 0 &&
      Number(reference) < seconds &&
      inspect < seconds * rate,
    'INSPECT_SECONDS outside run',
  )
const observation = inspect === -1 ? undefined : { frame: inspect, at: inspect / rate }
const misses = Array.from({ length: 8 }, () => ({ frame: 0, wallUs: 0, threadUs: 0 }))
let missCount = 0
// One-use storage per run. One-microsecond bins have fixed cost and no GC
// proportional to the session length. The largest duration is always exact.
class Timings {
  bins = new Uint32Array(65536)
  count = 0
  slow = 0
  max = 0
  total = 0
  worstAt = 0
  observe(us, sample) {
    this.count++
    this.total += us
    if (us > this.max) {
      this.max = us
      this.worstAt = sample / rate
    }
    if (us > budget) this.slow++
    this.bins[Math.min(65535, Math.floor(us))]++
  }
  percentile(fraction) {
    let n = Math.ceil(this.count * fraction)
    for (let j = 0; j < this.bins.length; j++) {
      n -= this.bins[j]
      if (n <= 0) return j
    }
    throw Error('No blocks')
  }
  toJSON() {
    return {
      mean: this.total / this.count,
      p50: this.percentile(0.5),
      p99: this.percentile(0.99),
      p999: this.percentile(0.999),
      max: this.max,
      worstAtSeconds: this.worstAt,
      overBudget: this.slow,
    }
  }
}
const wall = new Timings(),
  cpu = new Timings()
const startup = {}
assert.equal(typeof process.threadCpuUsage, 'function', 'Use a Node version with threadCpuUsage')
const { node, run, left, right, send, initMs } = offline({
  rate,
  seed,
  settings: profile(mode, 0, 0),
  seconds,
  mode,
  watch: true,
})
const tracing = process.env.TRACE === '1'
if (tracing) send('trace', true)
const size = node.dsp.memory.buffer.byteLength
let sum = 0,
  corr = 0,
  l2 = 0,
  r2 = 0,
  previous = 0,
  previousRight = 0,
  jump = 0,
  peak = 0,
  quiet = 0,
  largestGap = 0,
  blocks = 0,
  epoch = 1
let nextVary = 127 * rate
const start = performance.now()
for (let k = 0; k < seconds * rate; k += 128) {
  const c = process.threadCpuUsage()
  const t = performance.now()
  if (requestedMode === undefined && k && k >= epoch * rate * 60) {
    send(
      'params',
      profile(
        [0, 1, 2, 3, 0, 2, 1, 3, 2, 0, 3, 1][epoch % 12],
        Math.sin(epoch),
        Math.floor(epoch / 3) % 4,
      ),
    )
    epoch++
  }
  if (requestedMode === undefined && k >= nextVary) {
    send('vary', k + 1)
    nextVary += 127 * rate
  }
  const live = run()
  const elapsed = (performance.now() - t) * 1000
  const usage = process.threadCpuUsage(c)
  const thread = usage.user + usage.system
  if (k === 0) {
    startup.wallUs = elapsed
    startup.cpuUs = thread
  }
  if (k === inspect) {
    observation.wallUs = elapsed
    observation.threadUs = thread
  }
  if ((elapsed > budget || thread > budget) && missCount < misses.length) {
    const record = misses[missCount++]
    record.frame = k
    record.wallUs = elapsed
    record.threadUs = thread
  }
  cpu.observe(thread, k)
  wall.observe(elapsed, k)
  let e = 0
  for (let j = 0; j < 128; j++) {
    const x = left[j],
      y = right[j]
    if (startup.audibleAtMs === undefined && Math.max(Math.abs(x), Math.abs(y)) > 1e-4)
      startup.audibleAtMs = (1000 * (k + j)) / rate
    peak = Math.max(peak, Math.abs(x), Math.abs(y))
    jump = Math.max(jump, Math.abs(x - previous), Math.abs(y - previousRight))
    previousRight = y
    previous = x
    e += x * x + y * y
    corr += x * y
    l2 += x * x
    r2 += y * y
  }
  if (e < 1e-8) quiet += 128
  else quiet = 0
  largestGap = Math.max(largestGap, quiet)
  sum += e
  blocks++
  if (!live) break
}
const duration = (performance.now() - start) / 1000
const stats = {
  mode: requestedMode ?? 'all',
  seed,
  tracing,
  seconds,
  rate,
  blocks,
  wasmBytes: size,
  wall: duration,
  speed: seconds / duration,
  rms: Math.sqrt(sum / (256 * blocks)),
  corr: corr / Math.sqrt(l2 * r2),
  peak,
  jump,
  longestQuiet: largestGap / rate,
  startup: { compileMs, initMs, ...startup },
  budgetUs: budget,
  observation,
  firstMisses: misses.slice(0, missCount),
  wallUs: wall,
  threadUs: cpu,
}
console.log(JSON.stringify(stats, null, 2))
assert.equal(node.last.type, 'end')
assert.equal(node.last.time, seconds)
assert.equal(node.dsp.memory.buffer.byteLength, size)
assert(peak < 0.89 && stats.rms > 0.003 && jump < 0.35 && largestGap < rate && stats.corr < 0.98)

assert(duration < seconds && wall.percentile(0.99) < budget, 'Real-time budget exceeded')
