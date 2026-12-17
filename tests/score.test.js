import { test } from 'node:test'
import assert from 'node:assert/strict'
import { offline } from './offline.js'

test('the optional score follows the actual played slots and never changes the stereo stream', () => {
  const packets = []
  const a = offline({
    mode: 2,
    report: (data) => {
      if (data.type === 'sheet') packets.push(data)
    },
  })
  const b = offline({ mode: 2 })
  let announced = 0,
    opening = -1
  for (let i = 0; i < 375 * 10; i++) {
    // Subscribe in the very quantum of a swung sixteenth. Use the clean
    // engine as the clock so this still checks the race at different tempos.
    b.run()
    if (opening < 0 && b.node.dsp.score_step() >>> 16 === 3) {
      opening = i
      assert.equal(a.node.dsp.pulse_position() & 15, 2)
      a.send('sheet', true)
    }
    if (i === 3001) a.send('sheet', false)
    a.run()
    assert.deepEqual(a.left, b.left)
    assert.deepEqual(a.right, b.right)
    const { dsp } = a.node
    const code = dsp.score_step()
    if (!code) continue
    const step = code >>> 16
    const pos = dsp.pulse_position()
    assert.equal(pos & 15, step)
    if (opening >= 0 && i < 3001) {
      assert.equal(packets.at(-1).bar, pos >>> 4)
      assert.equal(packets.at(-1).step, step)
      assert.equal(!!packets.at(-1).rows, step === 0)
      announced++
    }
    assert.equal((dsp.pulse_grid(8) >>> step) & 1, (code >>> 11) & 1)
    for (let lane = 0; lane < 8; lane++) {
      assert.equal((dsp.pulse_grid(lane) >>> step) & 1, (code >>> lane) & 1)
    }
  }
  assert(opening > 0 && opening < 3001)
  assert.equal(packets.length, announced + 1)
  assert.equal(packets[0].rows.length, 9)
  assert.equal(packets[0].bar, 1)
  // The opening snapshot precedes the next swung pulse, in the same callback.
  assert.equal(packets[0].step, 2)
  assert.equal(packets[1].step, 3)
  assert.equal(packets[0].rows[0], 0x1111)
})
test('other scores never expose a stale Pulse grid', () => {
  for (const mode of [0, 1, 3]) {
    const a = offline({ mode, report: (e) => assert.notEqual(e.type, 'sheet') })
    a.send('sheet', true)
    for (let i = 0; i < 500; i++) a.run()
    assert.equal(a.node.dsp.pulse_position(), 0)
  }
})
