// Export the same records used by the browser, plus five set lists.
// No counters, local clock, device data or listener volume are exported.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { scenes, validate } from '../web/modes.js'
const dir = process.argv[2]
if (!dir) throw Error('node scripts/export-modes.mjs target/modes')
mkdirSync(dir, { recursive: true })
const set = (name, bpm, bars, blend, tracks) => ({
  ...scenes.find((s) => s.file.score === 'pulse').file,
  name,
  tempo: { min: bpm, max: bpm, daylight: 0 },
  set: { bars, blend, tracks },
})
for (const file of [
  ...scenes.map((s) => s.file),
  set('Ночной минимал', 116, 96, 16, ['minimal', 'dub']),
  set('Тёплый хаус', 121, 64, 16, ['deep', 'house', 'deep', 'dub']),
  set('Даб-техно', 120, 48, 16, ['dub']),
  set('Хаус', 120, 48, 16, ['house']),
  set('Долгий сет', 119, 128, 16, ['minimal', 'dub', 'deep', 'house']),
]) {
  writeFileSync(
    join(dir, file.name + '.forma.json'),
    JSON.stringify(validate(file), null, 2) + '\n',
  )
}
