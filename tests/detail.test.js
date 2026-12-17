import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Detail } from '../web/studio.js'

function frames(detail, n, interval, playing = true) {
  let changes = 0
  for (let i = 0; i < n; i++) changes += Number(detail.update(interval, playing))
  return changes
}

test('a single hitch or a pause cannot drop a level', () => {
  const d = new Detail()
  const width = d.width
  assert.equal(frames(d, 1, 180), 0)
  assert.equal(frames(d, 1, 17), 0)
  assert.equal(frames(d, 3, 46), 0)
  d.reset()
  assert.equal(frames(d, 3, 46), 0)
  assert.equal(d.width, width)
  assert.equal(frames(d, 1, 46), 1)
  assert(d.width < width)
})

test('recovery waits through a morph then restores one level at a time', () => {
  const d = new Detail()
  const full = d.width
  assert.equal(frames(d, 4, 94), 1)
  const reduced = d.width
  assert.equal(frames(d, 600, 16, false), 0)
  assert.equal(d.width, reduced)
  assert(d.update(16, true))
  assert(d.width > reduced && d.width < full)
  assert.equal(frames(d, 374, 16), 0)
  assert(d.update(16, true))
  assert.equal(d.width, full)
  assert.equal(frames(d, 500, 16), 0)
})

test('a failed trial doubles the recovery time and never exceeds a minute', () => {
  const d = new Detail()
  assert.equal(frames(d, 2, 166), 1)
  const low = d.width
  for (const wait of [6000, 12000, 24000, 48000, 60000, 60000]) {
    assert.equal(frames(d, wait / 16 - 1, 16), 0)
    assert(d.update(16, true))
    assert(d.width > low)
    assert.equal(frames(d, 4, 77), 1)
    assert.equal(d.width, low)
  }
  d.reset()
  assert.equal(frames(d, 6000, 33), 0)
  assert.equal(d.width, low)
})

test('a steady 50 Hz interval can recover from the lowest level after a burst', () => {
  const d = new Detail()
  assert.equal(frames(d, 2, 166), 1)
  const low = d.width
  frames(d, 8, 16)
  assert.equal(frames(d, 300, 20), 1)
  assert(d.width > low)
})

test('repeated missed refreshes ease the load even without a 40 ms stall', () => {
  const d = new Detail()
  assert.equal(frames(d, 180, 1000 / 30), 0)
  assert.equal(frames(d, 60, 1000 / 60), 0)
  assert.equal(frames(d, 1, 220), 0)
  for (let i = 0; i < 60; i++) {
    assert.equal(frames(d, 5, 16), 0)
    assert.equal(frames(d, 1, 34), 0)
  }
  const width = d.width
  assert.equal(frames(d, 18, 33), 1)
  assert(d.width < width)
  assert.equal(frames(d, 375, 16), 1)
  assert.equal(d.width, width)
  assert.equal(frames(d, 18, 33), 1)
  assert.equal(d.interval, 12000)
})

test('a pause clears the previous refresh rate and accumulated delays', () => {
  const d = new Detail()
  frames(d, 60, 16)
  assert.equal(frames(d, 8, 33), 0)
  d.reset()
  assert.equal(frames(d, 300, 33), 0)
  assert.equal(frames(d, 60, 16), 0)
  assert.equal(frames(d, 8, 33), 0)
})

test('a sustained mix of 60 Hz and missed frames lowers detail without penalising a steady 50 Hz start', () => {
  const d = new Detail()
  assert.equal(frames(d, 600, 20), 0)
  assert.equal(frames(d, 60, 17), 0)
  const width = d.width
  let changes = 0
  for (let i = 0; i < 24; i++)
    for (const ms of [16, 17, 24, 16, 25, 22, 17, 26])
      changes += Number(d.update(ms, false))
  assert.equal(changes, 1)
  assert(d.width < width)
})
