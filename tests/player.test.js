// A stalled constructor must not trap the play button in "starting".
// This test never constructs a native AudioContext or contacts a server.
import test from 'node:test'
import assert from 'node:assert/strict'
import { Player } from '../web/audio.js'
test('bounded startup, clean retry and no play on a late acknowledgement', async (t) => {
  let fire,
    worklet,
    closed = 0,
    loads = 0,
    errors = 0
  const fakeClock = {}
  const deadlines = []
  t.mock.method(globalThis, 'setTimeout', (fn, ms) => {
    deadlines.push(ms)
    fire = fn
    return fakeClock
  })
  t.mock.method(globalThis, 'clearTimeout', () => {})
  t.mock.method(console, 'error', () => {})
  t.mock.method(globalThis, 'fetch', () => {
    loads++
    return Promise.resolve({})
  })
  t.mock.method(WebAssembly, 'instantiateStreaming', async () => ({module:{}, instance:{}}))
  globalThis.window = globalThis
  globalThis.isSecureContext = true
  globalThis.AudioWorkletNode = class {
    constructor() {
      worklet = this
    }
    port = { postMessage() {} }
    connect() {}
    disconnect() {}
  }
  globalThis.AudioContext = class {
    audioWorklet = { addModule: async () => {} }
    async resume() {}
    async close() {
      closed++
    }
  }
  const p = new Player(
    () => {},
    () => {},
    () => {
      errors++
    },
  )
  const config = () => ({})
  await p.toggle(config)
  assert.deepEqual(deadlines, [45000, 8000])
  const stale = worklet.port.onmessage
  assert.equal(p.state, 'starting')
  await p.toggle(config)
  assert.equal(loads, 1)
  fire()
  assert.equal(p.state, 'idle')
  assert.equal(errors, 1)
  assert.equal(closed, 1)
  stale({ data: { type: 'ready' } })
  assert.equal(p.state, 'idle')
  await p.toggle(config)
  assert.equal(loads, 2)
  stale({ data: { type: 'ready' } })
  assert.equal(p.state, 'starting')
  worklet.port.onmessage({ data: { type: 'ready' } })
  assert.equal(p.state, 'running')
  p.dispose()
  assert.equal(closed, 2)
  assert.equal(errors, 1)
})
