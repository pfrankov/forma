import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { params } from '../web/profile.js'
import { offline } from './offline.js'
import { load, save } from '../web/settings.js'
import { scenes, snapshot, addMode, removeMode, limit, validate, maxBytes } from '../web/modes.js'

function prefs(data = {}) {
  const storage = new Map([['forma.preferences', JSON.stringify({ movement: true, ...data })]])
  globalThis.localStorage = {
    getItem: (k) => storage.get(k) ?? null,
    setItem: (k, v) => storage.set(k, v),
  }
  return load()
}
test('published set lists load in an empty library and reach the engine', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'forma-'))
  t.after(() => {
    rmSync(dir, { recursive: true, force: true })
    prefs()
  })
  execFileSync(process.execPath, ['scripts/export-modes.mjs', dir])
  const names = readdirSync(dir)
  assert.equal(names.length, 9)
  assert(names.includes('Даб-техно.forma.json'))
  assert(names.includes('Хаус.forma.json'))
  const p = prefs()
  for (const name of names) {
    const text = readFileSync(join(dir, name), 'utf8')
    assert(Buffer.byteLength(text) < maxBytes)
    const file = JSON.parse(text)
    assert.equal(file.name + '.forma.json', name)
    if (file.name === 'Хаус') {
      assert.deepEqual(file.tempo, { min: 120, max: 120, daylight: 0 })
      assert.deepEqual(file.set, { bars: 48, blend: 16, tracks: ['house'] })
    }
    if (scenes.some((s) => s.name === file.name)) file.name += ' 2'
    const id = addMode(p, file)
    p.mode = id
    assert.deepEqual(snapshot(p), file)
    const scene = scenes[id],
      settings = params(id, p.sound[id], 0)
    const engine = offline({ settings })
    for (let i = 0; i < 375; i++) engine.run()
    assert(engine.left.some((x) => x !== 0))
    assert.equal(settings[0], scene.base)
    if (file.set) {
      assert.deepEqual(Object.keys(scene.instruments), [])
      const first = ['minimal', 'dub', 'deep', 'house'].indexOf(file.set.tracks[0])
      assert.equal(engine.node.dsp.track(), first)
      assert.equal(engine.node.dsp.tempo(), settings[1])
    }
  }
  save(p)
  assert.deepEqual(load(), p)
})
test('a Pulse mode controls the set and tempo, orchestration is automatic', () => {
  const original = scenes[2].file
  const old = {
    ...original,
    name: 'До обновления',
    sound: { keys: 39, bass: 21 },
    players: { keys: { colour: 9 } },
  }
  const p = prefs({ mode: 4, packs: [old], sound: [null, null, null, null, new Array(17).fill(0)] })
  assert.equal(p.mode, 4)
  assert.deepEqual(p.sound[4], scenes[2].default)
  assert.deepEqual(snapshot(p), { ...original, name: old.name })
  assert.deepEqual(load(), p)
  assert.throws(() => validate({ ...original, players: {} }))
  assert.throws(() => validate({ ...original, sound: {} }))
  for (const f of [
    { format: 'unknown' },
    { name: '' },
    { name: 'x'.repeat(29) },
    { score: 'unknown' },
    { url: 'example' },
    { tempo: { min: 95, max: 120, daylight: 3 } },
    { set: { ...original.set, blend: 0 } },
    { set: { ...original.set, tracks: ['missing'] } },
    { set: { ...original.set, tracks: [] } },
    { set: { ...original.set, tracks: Array(9).fill('dub') } },
  ]) {
    assert.throws(() => addMode(p, { ...original, name: 'Вариант', ...f }))
    assert.equal(p.packs.length, 1)
  }
  prefs()
})
test('the library stays bounded and removing another mode preserves the selection', () => {
  const p = prefs()
  for (let i = 1; i <= limit; i++)
    p.mode = addMode(p, { ...scenes[i % 4].file, name: 'Вариант ' + i })
  const before = snapshot(p)
  assert.throws(() => addMode(p, { ...scenes[2].file, name: 'Сверх лимита' }))
  assert.throws(() => removeMode(p, 2))
  assert.equal(removeMode(p, 5), false)
  assert.deepEqual(snapshot(p), before)
  assert.equal(removeMode(p, p.mode), true)
  assert.equal(p.mode, 0)
  prefs()
})
test('user modes include independent instrument controls; invalid slots cannot reassign edits', () => {
  const p = prefs({
    packs: [{}, { ...scenes[0].file, name: 'Утро' }],
    mode: 5,
    sound: [null, null, null, null, [9], [48]],
  })
  assert.equal(p.mode, 4)
  assert.equal(p.sound[4][0], 48)
  p.instruments[4][6][4] = 24
  p.sound[4][6] = 0
  const file = snapshot(p)
  file.name = 'Вечер'
  const id = addMode(p, file)
  assert.deepEqual(scenes[id].instruments[6], [50, 50, 50, 50, 24])
  assert.equal(p.sound[id][6], 0)
  assert.equal(params(id, p.sound[id], 0)[34], -0.52)
  assert.equal(p.instruments[0][6][4], 50)
  prefs()
})
test('a new built-in does not take the selection or settings of a saved mode with the same name', () => {
  const file = { ...scenes[0].file, name: 'Неон' }
  const initial = prefs({
    packs: [file],
    mode: 4,
    sound: [null, null, null, null, [22]],
    instruments: [null, null, null, null, { 9: [9, 8, 52, 4, 3] }],
  })
  assert.equal(initial.mode, 4)
  assert.equal(scenes[4].name, 'Неон 2')
  assert.equal(initial.sound[4][0], 22)
  assert.deepEqual(initial.instruments[4][9], [9, 8, 52, 4, 3])
  assert.deepEqual(initial.sound[3], scenes[3].default)
  assert.deepEqual(load(), initial)
  const neon = scenes[3].file
  assert.deepEqual(Object.keys(scenes[3].instruments), [])
  for (const added of [{ sound: {} }, { players: {} }, { set: scenes[2].file.set }])
    assert.throws(() => validate({ ...neon, ...added }))
  initial.mode = 3
  save(initial)
  assert.deepEqual(snapshot(load()), neon)
  prefs()
})

test('retiring a score preserves unrelated files, slots and edits across the first and subsequent loads', () => {
  const file = { ...scenes[0].file, name: 'Сад' }
  const gone = { ...file, score: 'work', name: 'Концентрация' }
  assert.deepEqual(
    scenes.slice(0, 4).map((v) => v.file.score),
    ['meditate', 'sleep', 'pulse', 'neon'],
  )
  assert.throws(() => validate(gone))
  for (const [before, after] of [
    [0, 0],
    [1, 0],
    [2, 1],
    [3, 2],
    [4, 3],
    [5, 0],
    [6, 4],
  ]) {
    const p = prefs({
      factoryCount: 5,
      mode: before,
      packs: [gone, file],
      sound: [[99], [17], [25], null, null, [81], [46]],
      instruments: [{}, { 6: [98] }, { 8: [4] }, {}, {}, { 9: [8] }, { 9: [19] }],
      movement: false,
      adaptive: false,
      level: 0,
    })
    assert.equal(p.mode, after)
    assert.equal(p.level, 0)
    assert(!p.adaptive && !p.movement)
    assert.deepEqual(p.packs, [file])
    assert.deepEqual(
      p.sound.map((a) => a[0]),
      [17, 25, 60, 37, 46],
    )
    assert.deepEqual(
      [p.instruments[0][6][0], p.instruments[1][8][0], p.instruments[4][9][0]],
      [98, 4, 19],
    )
    localStorage.setItem('forma.preferences', JSON.stringify({ mode: 1, level: 100 }))
    assert.deepEqual(load(), p)
  }
  prefs()
})
