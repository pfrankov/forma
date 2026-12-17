import test from 'node:test'
import assert from 'node:assert/strict'
import { offline, profile } from './offline.js'
import { partOrder } from '../web/profile.js'

// Measure the actual worklet output on the musical grid, independently
// of the command timestamps. One millisecond of stereo edge energy per bin.
function contacts(seed, bpm, layer, steps, quietBefore = 0) {
  const rate = 48000
  const settings = profile(2)
  for (const id of partOrder) if (id !== layer) settings[id + 2] = 0
  const player = offline({ mode: 2, seed, rate, settings })
  const starts = steps.map(([bar, step]) => Math.round(((bar - 1) * 16 + step - 1) * rate * 15 / bpm))
  const windows = starts.map(() => new Float64Array(quietBefore + 60))
  let i = 0
  for (let sample = 0; i < starts.length; sample += 128) {
    player.run()
    const start = starts[i] - sample - quietBefore * 48
    if (start >= 128) continue
    for (let j = Math.max(start, 0); j < 128; j++) {
      const age = j - start
      if (age >= 48 * windows[i].length) {
        i++
        break
      }
      if (j && age % 48) {
        windows[i][Math.floor(age / 48)] += Math.abs(player.left[j] - player.left[j - 1])
          + Math.abs(player.right[j] - player.right[j - 1])
      }
    }
  }
  return windows.map((bins, index) => {
    const window = bins.subarray(quietBefore)
    const peak = Math.max(...window)
    assert(peak > 0)
    if (quietBefore) {
      const preceding = Math.max(...bins.subarray(0, quietBefore))
      assert(preceding < 0.1 * peak, 'early entry at ' + steps[index])
    }
    return window.findIndex((x) => x >= 0.45 * peak)
  })
}

test('the plucked bass speaks at the beat across the lower and upper strings', () => {
  const hits = contacts(5691, 126, 8, [[9, 1], [9, 7], [9, 11], [10, 1]])
  assert(Math.max(...hits) <= 12, JSON.stringify(hits))
})

test('the first chord and the reply share the early edge of their subdivision', () => {
  const hits = contacts(5691, 126, 9, [[1, 2], [1, 7]])
  assert(Math.max(...hits) <= 10, JSON.stringify(hits))
})

test('the two layers of a backbeat speak together on the third beat', () => {
  const hits = contacts(10237, 150, 15, [[2, 9], [4, 9], [6, 9], [8, 9]])
  assert(Math.max(...hits) <= 7, JSON.stringify(hits))
})

test('the exposed clap in the second jazz break stays on the beat without the kick', () => {
  const hits = contacts(5691, 126, 15, [[141, 5], [141, 13], [142, 5], [142, 13], [143, 5], [143, 13]])
  assert(Math.max(...hits) <= 8, JSON.stringify(hits))
})

test('the echo lead is quiet before its beat and audible on it, including the approach to 1:08', () => {
  const hits = contacts(15014, 115, 9, [
    [20, 13], [25, 1], [26, 13], [28, 13], [31, 1], [32, 13], [34, 13], [36, 13],
  ], 150)
  assert(Math.max(...hits) <= 12, JSON.stringify(hits))
})
