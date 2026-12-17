// The same data format defines factory modes, files and user creations.
// Score names are identifiers for the compiled musicians. A file contains no code.
export const format = 'forma.mode/1'
export const limit = 16
export const maxBytes = 16384
export const tracks = {
  minimal: 'Минимал-техно',
  dub: 'Даб-техно',
  deep: 'Дип-хаус',
  house: 'Хаус',
}
export const scores = ['meditate', 'sleep', 'pulse', 'neon']
const moods = ['Плавные волны', 'Длинные созвучия', '', 'Синтезаторная медитация']
export const soundKeys = [
  'energy',
  'brightness',
  'room',
  'attack',
  'colour',
  'decay',
  'guitar',
  'mallet',
  'bass',
  'keys',
  'strings',
  'width',
  'haze',
  'depth',
  'variation',
  'drums',
  'wind',
]
export const partOrder = [8, 15, 6, 9, 7, 10, 16]
export const layers = [9, 6, 7, 10, 16, 8, 15]
export const neutral = Object.freeze([50, 50, 50, 50, 50])
const controls = ['attack', 'colour', 'decay', 'distance', 'balance']
// The two electronic scores own their instrumentation and balance.
const pulseSound = {
  energy: 60,
  brightness: 54,
  room: 56,
  attack: 57,
  colour: 56,
  decay: 48,
  // The second hand on the plucked bus has its own seat and meter.
  guitar: 82,
  bass: 83,
  keys: 81,
  width: 79,
  haze: 34,
  depth: 82,
  variation: 70,
  drums: 90,
}
const neonSound = {
  energy: 37,
  brightness: 57,
  room: 88,
  attack: 39,
  colour: 61,
  decay: 78,
  // The plucked bus carries the generated arpeggio in this score.
  guitar: 72,
  bass: 74,
  keys: 69,
  strings: 78,
  width: 87,
  haze: 57,
  depth: 78,
  variation: 54,
}
const builtin = [
  {
    name: 'Медитация',
    score: 'meditate',
    tempo: { min: 54, max: 71, daylight: 4 },
    sound: {
      energy: 38,
      brightness: 48,
      room: 73,
      attack: 31,
      colour: 66,
      decay: 69,
      guitar: 67,
      mallet: 72,
      bass: 58,
      keys: 63,
      strings: 84,
      width: 75,
      haze: 72,
      depth: 87,
      variation: 48,
      wind: 64,
    },
  },
  {
    name: 'Сон',
    score: 'sleep',
    tempo: { min: 46, max: 58, daylight: 2 },
    sound: {
      energy: 21,
      brightness: 26,
      room: 82,
      attack: 18,
      colour: 25,
      decay: 71,
      bass: 55,
      keys: 52,
      strings: 84,
      width: 64,
      haze: 86,
      depth: 78,
      variation: 32,
    },
  },
  {
    name: 'Пульс',
    score: 'pulse',
    tempo: { min: 117, max: 132, daylight: 2 },
    set: { bars: 48, blend: 16, tracks: ['minimal', 'dub', 'deep', 'house'] },
  },
  { name: 'Неон', score: 'neon', tempo: { min: 44, max: 60, daylight: 2 } },
]
export const factoryCount = builtin.length
export const tempos = [
  [48, 90],
  [42, 70],
  [96, 140],
  [38, 72],
]
const object = (x) => x !== null && typeof x === 'object' && !Array.isArray(x)
const only = (o, keys) => object(o) && Object.keys(o).every((k) => keys.includes(k))
const integer = (n, lo, hi) => Number.isInteger(n) && n >= lo && n <= hi
export const percent = (n) => integer(n, 0, 100)
const requireField = (ok, msg) => {
  if (!ok) throw new Error(msg)
}
export function validate(file) {
  requireField(
    only(file, ['format', 'name', 'score', 'tempo', 'sound', 'players', 'set']) &&
      file.format === format,
    'Откройте файл режима .forma.json.',
  )
  const { name, score, tempo, sound, players, set } = file
  requireField(
    typeof name === 'string' &&
      name.trim() === name &&
      /^[\p{L}\p{M}\p{N} .()_+&–—-]{1,28}$/u.test(name) &&
      /[\p{L}\p{N}]/u.test(name),
    'Название должно содержать от 1 до 28 символов, включая букву или цифру.',
  )
  const base = scores.indexOf(score)
  requireField(base >= 0, 'Неизвестная партитура.')
  const [lo, hi] = tempos[base]
  requireField(
    only(tempo, ['min', 'max', 'daylight']) &&
      integer(tempo.min, lo, hi) &&
      integer(tempo.max, tempo.min, hi) &&
      integer(tempo.daylight, 0, 8),
    'Проверьте диапазон темпа.',
  )
  if (base < 2) {
    const allowed = Object.keys(builtin[base].sound)
    requireField(
      only(sound, allowed) && allowed.every((k) => percent(sound[k])),
      'Проверьте уровни и набор инструментов.',
    )
    if (players !== undefined) {
      const names = layers.map((i) => soundKeys[i]).filter((k) => allowed.includes(k))
      requireField(
        only(players, names) &&
          Object.values(players).every((p) => only(p, controls) && Object.values(p).every(percent)),
        'Проверьте настройки инструментов.',
      )
    }
  }
  if (base === 3)
    requireField(
      sound === undefined && set === undefined && players === undefined,
      'В «Неоне» состав выбирает генератор.',
    )
  if (base === 2) {
    requireField(
      sound === undefined &&
        players === undefined &&
        only(set, ['bars', 'blend', 'tracks']) &&
        [32, 48, 64, 96, 128].includes(set.bars) &&
        [4, 8, 16].includes(set.blend) &&
        Array.isArray(set.tracks) &&
        integer(set.tracks.length, 1, 8) &&
        set.tracks.every((k) => typeof k === 'string' && Object.hasOwn(tracks, k)),
      'Проверьте стили и длину перехода.',
    )
  } else requireField(set === undefined, 'Список треков доступен для «Пульса».')
  return file
}

export function sceneOf(file) {
  validate(file)
  const { name, score, tempo, sound, players, set } = file
  const base = scores.indexOf(score)
  const defaults = soundKeys.map(
    (k) => (base === 3 ? neonSound : base === 2 ? pulseSound : sound)[k] ?? 0,
  )
  const instruments =
    base >= 2
      ? {}
      : Object.fromEntries(
          layers
            .filter((i) => Object.hasOwn(sound, soundKeys[i]))
            .map((i) => [i, controls.map((k) => players?.[soundKeys[i]]?.[k] ?? 50)]),
        )
  const list = set?.tracks
  const mood = list
    ? list.length === 1
      ? tracks[list[0]]
      : tracks[list[0]] + ' → ' + tracks[list.at(-1)].toLocaleLowerCase('ru')
    : moods[base]
  const plan = set
    ? [
        set.bars,
        set.blend,
        list.length,
        list.reduce((n, k, i) => n | (Object.keys(tracks).indexOf(k) << (2 * i)), 0),
      ]
    : [0, 0, 0, 0]
  return { file, base, name, tempo, mood, default: defaults, instruments, plan }
}
export const scenes = builtin.map((s) => sceneOf({ format, ...s }))
// The eight two-bit slots below bit 16 belong to the authored route.
// Only the built-in set can start partway round its circle.
scenes[2].plan[3] |= 1 << 16
scenes[2].mood = 'Минимал-техно и хаус'
export function snapshot(p, mode = p.mode) {
  const scene = scenes[mode]
  const file = structuredClone(scene.file)
  if (scene.base >= 2) return file
  for (const [i, k] of soundKeys.entries())
    if (Object.hasOwn(file.sound, k)) file.sound[k] = p.sound[mode][i]
  const players = {}
  for (const [id, values] of Object.entries(p.instruments[mode])) {
    const changed = Object.fromEntries(
      controls.flatMap((key, i) => (values[i] === 50 ? [] : [[key, values[i]]])),
    )
    if (Object.keys(changed).length) players[soundKeys[id]] = changed
  }
  delete file.players
  if (Object.keys(players).length) file.players = players
  return validate(file)
}
export function freeName(name) {
  let candidate = name
  for (let i = 2; scenes.some((s) => s.name.toLowerCase() === candidate.toLowerCase()); i++) {
    const suffix = ' ' + i
    candidate =
      Array.from(name)
        .slice(0, 28 - suffix.length)
        .join('')
        .trimEnd() + suffix
  }
  return candidate
}
export function addMode(p, file) {
  if (p.packs.length >= limit)
    throw Error('В библиотеке уже 16 режимов. Освободите место, удалив один из них.')
  const scene = sceneOf(file)
  if (scenes.some((s) => s.name.toLowerCase() === scene.name.toLowerCase()))
    throw Error('Такое название уже есть. Выберите другое.')
  p.packs.push(file)
  p.sound.push([...scene.default])
  p.instruments.push(structuredClone(scene.instruments))
  scenes.push(scene)
  return scenes.length - 1
}
export function removeMode(p, index) {
  if (!Number.isInteger(index) || index < factoryCount || index >= scenes.length)
    throw Error('Нельзя удалить встроенный режим.')
  const base = scenes[index].base
  const active = p.mode === index
  p.packs.splice(index - factoryCount, 1)
  scenes.splice(index, 1)
  p.sound.splice(index, 1)
  p.instruments.splice(index, 1)
  if (active) p.mode = base
  else if (p.mode > index) p.mode--
  return active
}
