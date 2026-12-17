import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { maxBytes, scenes } from '../web/modes.js'

function files(t) {
  const folder = mkdtempSync(join(tmpdir(), 'forma-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  return (name) => join(folder, name)
}
function render(out, plan, seconds, from = 0, seed = 782357) {
  execFileSync(process.execPath, ['scripts/render.mjs', out, plan, seconds, seed], {
    stdio: 'pipe',
    env: { ...process.env, FROM_SECONDS: String(from) },
  })
  return readFileSync(out)
}
test('a late excerpt includes the actual history, filter tails and partial edge blocks', (t) => {
  const file = files(t)
  const mode = file('Даб-техно.forma.json')
  execFileSync(process.execPath, ['scripts/export-modes.mjs', file('.')])
  const full = render(file('full.wav'), mode, 8)
  const from = 2.013
  const segment = render(file('segment.wav'), mode, 4, from)
  assert.equal(segment.length, 44 + 4 * 48000 * 4)
  assert.equal(segment.readUInt32LE(40), segment.length - 44)
  const begin = 44 + Math.round(from * 48000) * 4
  const bytes = 2 * 48000 * 4
  assert(segment.subarray(44, 44 + bytes).equals(full.subarray(begin, begin + bytes)))
  assert(!render(file('other.wav'), '2', 8).equals(full))
})
test('the CLI accepts browser scores, rejects invalid files and bounds pre-roll', (t) => {
  const file = files(t)
  const path = file('probe.forma.json')
  const out = file('probe.wav')
  writeFileSync(path, JSON.stringify(scenes[3].file))
  assert(render(out, path, 2).equals(render(out, '3', 2)))
  for (const bad of [-1, 10801, 'nan']) assert.throws(() => render(out, path, 1, bad))
  assert.throws(() => render(out, '32', 1, 1))
  writeFileSync(path, JSON.stringify({ ...scenes[3].file, score: 'missing' }))
  assert.throws(() => render(out, path, 1))
  writeFileSync(path, ' '.repeat(maxBytes) + JSON.stringify(scenes[3].file))
  assert.throws(() => render(out, path, 1))
})
