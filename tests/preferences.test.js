import test from 'node:test'
import assert from 'node:assert/strict'
import { load, save } from '../web/settings.js'
import { scenes, params, partOrder, neutral, layers } from '../web/profile.js'

function using(options) {
  const state = new Map([['forma.preferences', JSON.stringify({ movement: false, ...options })]])
  globalThis.localStorage = {
    getItem: (k) => state.get(k) ?? null,
    setItem: (k, x) => {
      assert.equal(k, 'forma.preferences.2')
      state.set(k, x)
    },
  }
}
test('split the two previous group faders only once, preserve edits and enable new bass', () => {
  using({
    mode: 2,
    sound: [scenes[0], ...scenes.slice(0, 2)].map((s, i) => {
      const a = s.default.slice(0, 15)
      a[8] = i === 0 ? 72 : 0
      a[10] = 62
      a[0] = 16
      return a
    }),
  })
  const p = load()
  assert.deepEqual(
    p.sound.map((a) => a.slice(-2)),
    [
      [0, 62],
      [0, 0],
      [90, 0],
      [0, 0],
    ],
  )
  assert.equal(p.mode, 1)
  assert.equal(p.sound[1][0], 16)
  assert.deepEqual(
    p.sound.map((a) => a[8]),
    [58, 55, 83, 74],
  )
  assert.deepEqual(load(), p)
  p.sound[1][8] = 0
  p.instruments[1][8][3] = 22
  save(p)
  assert.deepEqual(load(), p)
})
test('unavailable faders stay off, a fully muted scene stays muted', () => {
  const sound = [null, ...scenes.map((s) => Array.from(s.default))]
  for (const k of layers) sound[1][k] = 0
  sound[2][8] = 0
  using({ sound })
  const p = load()
  for (const k of layers) assert.equal(p.sound[0][k], 0)
  assert.deepEqual(Object.keys(p.instruments[1]), ['8', '9', '10'])
  assert.equal(p.sound[1][8], 55)
  assert.equal(p.sound[1][6], 0)
})
test('each instrument owns five independent controls, reset restores the global setting', () => {
  using({})
  const p = load()
  for (const [mode, scene] of scenes.slice(0, 2).entries()) {
    const expected = params(mode, scene.default, 0)
    for (const id of layers.filter((id) => scene.default[id])) {
      const faders = p.instruments[mode][id]
      assert.deepEqual(faders, neutral)
      for (let k = 0; k < 5; k++) {
        faders[k] = 0
        const actual = params(mode, scene.default, 0, null, p.instruments[mode])
        const pos = 20 + 5 * partOrder.indexOf(id) + k
        assert.equal(actual[pos], -1)
        actual[pos] = 0
        assert.deepEqual(actual, expected)
        faders[k] = 50
      }
    }
  }
})
