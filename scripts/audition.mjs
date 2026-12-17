// Native offline fixture. Supply one or more names, eg "node scripts/audition.mjs neon".
import { mkdirSync, writeFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { params, scenes } from '../web/profile.js'
const examples = {
  neon: [3, 782357, 5, 13, 1, 121, 149],
  sleep: [1, 782357, 7, 13, 17, 145, 381],
  meditate: [0, 782357, 5, 15, 39, 111, 349],
  pulse: [2, 981884622, 5, 10, 45, 146, 304],
  keys: [2, 601896714, 5, 12, 14, 135, 313],
}
const root = fileURLToPath(new URL('../', import.meta.url))
const folder = root + 'target/audition/'
const selected = [...new Set(process.argv.slice(2))]
if (!selected.length || !selected.every((name) => Object.hasOwn(examples, name)))
  throw Error('Choose neon, sleep, meditate, pulse or keys')
mkdirSync(folder, { recursive: true })
const lines = selected.map((name) => {
  const [mode, ...settings] = examples[name],
    scene = scenes[mode]
  writeFileSync(
    folder + name + '.settings',
    params(mode, scene.default, 0, null, scene.instruments, -2).join(' '),
  )
  return [name, ...settings].join(' ')
})
writeFileSync(folder + 'list.txt', lines.join('\n'))
execFileSync(
  'cargo',
  [
    'test',
    '--locked',
    '--release',
    '-p',
    'forma-synth',
    'audition::same_score_with_other_instruments',
    '--',
    '--ignored',
    '--nocapture',
  ],
  { stdio: 'inherit', cwd: root, env: { ...process.env, FORMA_AUDITION: folder } },
)
