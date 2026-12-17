import { scenes, layers, partOrder, neutral } from './modes.js'
export { scenes, layers, partOrder, neutral }
export function daytime(now) {
  return atHour(now.getHours() + now.getMinutes() / 60)
}
export function atHour(h) {
  if (!(h >= 0 && h < 24)) throw Error('Hour outside 0..24')
  // Two-hour crossfades. Brightness alone cannot distinguish dusk from dawn.
  const habitat =
    h < 4
      ? 3
      : h < 6
        ? 3 + (h - 4) / 2
        : h < 9
          ? 0
          : h < 11
            ? (h - 9) / 2
            : h < 16
              ? 1
              : h < 18
                ? 1 + (h - 16) / 2
                : h < 22
                  ? 2
                  : 2 + (h - 22) / 2
  const sky = Math.cos(((h - 14) * Math.PI) / 12)
  const [name, icon] =
    h < 5 || h >= 23
      ? ['Ночь', 'sleep']
      : h < 10
        ? ['Утро', 'sunset']
        : h < 17
          ? ['День', 'sun']
          : ['Вечер', 'sunset']
  return { sky, name, icon, habitat }
}
export const landscapes = [
  'Птицы у ручья',
  'Вода и листва',
  'Вечерние сверчки',
  'Волны у берега',
  'Ручей и листва',
]

export function params(
  mode,
  profile,
  sky,
  solo = null,
  instruments = scenes[mode].instruments,
  habitat = -1,
) {
  const e = profile[0] / 100
  const { base, tempo, plan } = scenes[mode]
  const bpm = Math.round(tempo.min + (tempo.max - tempo.min) * e + tempo.daylight * sky)
  return [
    base,
    bpm,
    ...profile.map((x, i) => (solo !== null && layers.includes(i) && solo !== i ? 0 : x / 100)),
    sky,
    ...partOrder.flatMap((id) => (instruments[id] ?? neutral).map((value) => (value - 50) / 50)),
    ...plan,
    base === 0 && solo === null ? habitat : -2,
    partOrder.reduce((mask, id, i) => (profile[id] > 0 ? mask | (1 << i) : mask), 0),
  ]
}

export function layerName(mode, id) {
  const base = scenes[mode].base
  if (base === 3) return { 6: 'Арпеджио', 8: 'Бас', 9: 'Соло', 10: 'Аккорд' }[id]
  switch (id) {
    case 6:
      return 'Гитара'
    case 7:
      return 'Арфа'
    case 8:
      return 'Бас'
    case 9:
      return 'Клавиши'
    case 10:
      return 'Смычковые'
    case 15:
      return 'Ударные'
    case 16:
      return 'Духовые'
  }
}

export function action(mode, layer, group) {
  const active = group ?? [33, 33, 15, 45][scenes[mode].base]
  return active & (1 << partOrder.indexOf(layer)) ? 'Соло' : 'Пример'
}
