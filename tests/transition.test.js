import test from 'node:test'
import { offline, profile } from './offline.js'
import assert from 'node:assert/strict'
import {
  selection,
  pairs,
  transitionMeter,
  seconds,
  changeAt,
} from '../scripts/transition-cases.mjs'

test('transition checks can select directions once, without launching a second render', () => {
  assert.equal(selection([]), null)
  assert.deepEqual(selection(['--pairs']), pairs)
  assert.deepEqual(selection(['--pairs', '23', '13', '23']), ['23', '13'])
  assert.throws(() => selection(['--pairs', '33']))
  assert.throws(() => selection(['--bad']))
})

test('meter keeps pre, post, trough and peak at the seam across buffer boundaries', () => {
  const meter = transitionMeter(10)
  for (let i = 0; i < seconds; i++) {
    const part = Array(10).fill(i === changeAt ? -0.25 : i === changeAt + 2 ? 0.5 : 1)
    for (const a of [part.slice(0, 3), part.slice(3)]) meter.add(a, a)
  }
  const r = meter.summary()
  assert.equal(r.correlation, 1)
  assert.equal(r.balanceDb, 0)
  assert.equal(r.preDb, 0)
  assert.equal(r.postDb, 0)
  assert.equal(r.maxStep, 1.25)
  assert(Math.abs(r.troughDb + 12.0412) < 0.0001)
  assert(Math.abs(r.bridgeDb + 1.50515) < 0.0001)
  assert.throws(() => transitionMeter(20).summary())
  const oneChannel = transitionMeter(1)
  for (let i = 0; i < seconds; i++) oneChannel.add([0.1], [0])
  assert.throws(() => oneChannel.summary())
})

test('the Neon chord carries into the bowed entrance and leaves the reverse pickup quiet', () => {
  const rate = 48000
  for (const [seed, mode] of [[6666006, 3], [3194661, 3], [782357, 1]]) {
    const s = offline({ seed, mode, rate })
    const meter = transitionMeter(rate)
    for (let at = 0; at < rate * seconds; at += 128) {
      if (at === changeAt * rate) s.send('params', profile(mode === 3 ? 1 : 3))
      s.run()
      meter.add(s.left, s.right)
    }
    const levels = meter.summary()
    const context = JSON.stringify({ seed, mode, levels })
    assert(Math.abs(levels.bridgeDb) < 5, context)
    assert(levels.troughDb > -7, context)
  }
})
