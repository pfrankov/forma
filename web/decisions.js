// This module names recorded outcomes. Pitch costs, candidate ordering,
// source selection, orchestration and masks all come from the Rust score.
import { tracks } from './modes.js'
import { indexOf, atIndex } from './trace.js'
const tones = ['C', 'C♯', 'D', 'E♭', 'E', 'F', 'F♯', 'G', 'A♭', 'A', 'B♭', 'B']
export const pitch = (n) => tones[n % 12] + (Math.floor(n / 12) - 1)
export const tone = (n) => tones[n % 12]
export const syllable = (n) =>
  [
    'до',
    'до-диез',
    'ре',
    'ми-бемоль',
    'ми',
    'фа',
    'фа-диез',
    'соль',
    'ля-бемоль',
    'ля',
    'си-бемоль',
    'си',
  ][n % 12]
export const hit = (mask, s) => Boolean(mask & (1 << s))
export const names = [
  'Язычковый духовой',
  'Струнный ансамбль',
  'Электропиано',
  'Гитара',
  'Пианино',
  'Рояль',
  'Бас',
  'Маримба',
  'Арфа',
  'Смычковые',
  'Клавинет',
  'Орган',
  'Wurlitzer',
  'FM-пиано',
  'Арфа',
  'Синтезатор',
  'Электропиано',
  'Соло синтезатора',
  'Синтезаторный аккорд',
  'Суббас',
  'Бас-гитара и орган',
  'Бочка',
  'Хлопок',
  'Закрытый хэт',
  'Открытый хэт',
  'Перкуссия',
  'Шейкер',
  'Импульс Unitra',
  'Мягкое FM-пиано',
  'Короткий аккорд Unitra',
  'Струнный регистр Unitra',
  'Короткий бас Unitra',
  'Округлый бас Unitra',
  'Полный регистр Unitra',
  'Бас с атакой струны',
  'Бас с акцентом на щипке',
  'Резонансный синтезатор',
  'Широкий синтезаторный аккорд',
  'Фортепиано с фетром',
  'Электрогитара · Höfner',
  'Контрабас · пиццикато',
  'Мягкий саб-бас',
  'Импульсный бас',
  'Маримба',
  'Арфа с эхо',
  'Электрогитара · Gretsch',
  'Рояль Kawai',
  'Фисгармония',
  'Мягкий щипок',
  'Приглушённый щипок',
  'Тенор-саксофон',
  'Труба с сурдиной',
  'Мягкая медь',
  'Округлая валторна',
  'Яркая медь',
  'Широкий унисон',
  'Смычковый регистр',
  'Обод и бонго',
]
export const buses = [
  'Бас',
  'Ударные',
  'Щипковые',
  'Клавиши',
  'Ударные с тоном',
  'Смычковые',
  'Духовые',
  'Ореол',
]
export const styles = Object.values(tracks)
export const grounds = ['', 'Перебор с эхом', 'Ломаный ритм', 'Джазовый хаус']
const parts = ['Тема', 'Ответ', 'Подъём', 'Ожидание', 'Вершина', 'Разрежение', 'Возврат', 'Завершение', 'Сведение']
export function groundPhrase(s) {
  if (s.overlap) return 'Обе партии подчиняются общей гармонии перехода. Бас меняется на такте ' + (s.bass_at + 1) + ' из ' + s.blend + '.'
  if (s.ground === 1)
    return 'Перебор задаёт восьмые. Через три шестнадцатых щипок отзывается в другом канале. Бас меняет опору под знакомым движением.'
  if (s.ground === 2) {
    const shape = [
      '',
      'Щипок ведёт восьмые. Одинаковые соседние ноты могут прозвучать за одно касание.',
      'Восемь пульсаций в такте сгруппированы по три, три и две. Ответ приходится на слабую долю.',
      'Одна нота проходит через несколько долей. После неё остаётся место для ответа баса.',
      'После паузы в начале фразы щипок смещается между долями. Бочка удерживает темп.',
    ]
    return 'Бочка и бас делят два такта. ' + (shape[s.phrasing] || 'Первые касания задают интервалы темы.')
  }
  if (s.ground === 3)
    return 'Пульс держат бочка и бас. На длинных участках клавиши и духовой по очереди развивают одну фразу, оставляя место для ответа.'
  return ''
}
export function groovePhrase(s) {
  if (s.breakdown)
    return [
      'При разрежении счёт остаётся у баса. Бочка постепенно возвращает четверти.',
      'Хлопок смещается ко второй доле. Четвёртая остаётся свободной. В ответе есть место для мелодии.',
      'Чередование хэтов сохраняет движение. Бочка редеет к ответу, хлопок возвращается в конце.',
      'Между ударами бочки больше места. Одиночные хлопки уступают место возвращению ноты.',
      'Бас подхватывает слабую долю риффа. Бочка отмечает начало такта и отходит перед затактом.',
      'Длинная мелодическая дуга. В середине фразы бас дважды начинает с первой доли и повторяет ритм второй половины такта. Перед возвратом он снова играет с синкопой.',
      'Под протяжной нотой бас сохраняет место первой атаки. Бочка на время переходит на половинные.',
      'Бас и бочка повторяют вопрос через такт. Хлопок на вторую долю отмечает ответ.',
    ][s.breakdown - 1]
  if (!s.house_feel) return ''
  return [
    'Октавы. Бас отвечает в верхнем регистре, клавиши связывают акценты.',
    'Ломаная бочка. Удар между долями подхватывает бас. Свинг оттягивает слабые шестнадцатые.',
    'Длинный аккорд. Клавиши держат созвучие, бас отвечает квинтой. Хлопки держат вторую и четвёртую доли.',
    'Тресильо. Восемь восьмых делятся на группы 3 + 3 + 2. Между акцентами остаётся место для ответа.',
  ][s.house_feel - 1]
}
export function entrance(s) {
  if (!s.entrance) return ''
  const i = s.entrance - 1
  if (s.mode === 2) {
    if (s.ground) {
      const intro = [
        '',
        'Вначале играет только перебор. Бочка вступает в такте ' + (1 + Math.floor((s.first_kick - 1) / 16)) + '.',
        s.first_kick > 1
          ? 'Сначала звучит бас. Бочка вступит в такте ' + (1 + Math.floor((s.first_kick - 1) / 16)) + '.'
          : 'Бочка задаёт двухтактовый рисунок. На третьей доле второго такта вступит хлопок.',
        'Аккорды вступают между ударами. Основная линия баса начинается в девятом такте.',
      ]
      return grounds[s.ground] + ', ' + Math.round(s.bpm) + ' уд/мин. ' + intro[s.ground] +
        ' Басовая партия — ' + names[s.low_patch].toLocaleLowerCase('ru') + '.'
    }
    const intention = [
      'Бас открывает такт. Клавиши вступают позже и оставляют место для эха.',
      'Длинная басовая нота задаёт пульс.',
      'Мелодия входит с короткого затакта.',
      'Рисунок растёт из коротких ударов.',
      'Тема сразу получает полный рисунок.',
      'Удары группируются вокруг сдвинутого баса.',
      'Под первым длинным созвучием бас вступает между долями.',
      'Сначала слышен ритм, затем входит тема.',
    ][i]
    const first = s.first_kick - 1
    const drum =
      first === 0
        ? 'Бочка входит на первой доле.'
        : 'Бочка вступает в такте ' +
          (1 + Math.floor(first / 16)) +
          ' на шаге ' +
          (1 + (first % 16)) +
          '.'
    return (
      styles[s.style] +
      ', ' +
      Math.round(s.bpm) +
      ' уд/мин. ' +
      intention +
      ' ' +
      drum +
      ' Внизу звучит ' +
      names[s.low_patch].toLocaleLowerCase('ru') +
      '.'
    )
  }
  if (s.mode < 2 && !s.held_a && !s.held_b && !s.held_c) return ''
  const entry = [
    'Голоса созвучия входят почти вместе.',
    'Сначала выделяется верхний голос. Ниже него постепенно раскрывается аккорд.',
    s.mode < 2
      ? 'Первый такт ведёт нижняя струна. Остальные голоса вступают в следующем такте.'
      : 'Нижний голос звучит первым, верхний раскрывается последним.',
    'Из середины аккорда вырастают крайние голоса.',
  ][i]
  return s.mode === 3 && s.figure ? entry + ' У темы и перебора разные места для атаки.' : entry
}
export const changes = [
  'Плавное сведение',
  'Эхо',
  'Фильтр',
  'Перкуссия',
  'Ранний бас',
  'Поздний бас',
]
export const gesture = ['', 'Вопрос', 'Ответ', 'Подъём', 'Окончание']
const rows = [
  [null, null, null, null, 'Бас', 'Мелодия', 'Аккомп.', 'Струны'],
  [null, null, null, null, 'Бас', 'Мелодия', null, 'Струны'],
  ['Бочка', 'Хлопок', 'Хэты', 'Перкуссия', 'Бас', 'Клавиши', 'Подголосок', 'Аккорд'],
  [null, null, null, null, 'Бас', 'Тема', 'Арпеджио', 'Аккорд'],
]
export function lanes(s) {
  if (s.mode !== 2 || !(s.ground || s.ground_other || s.ground_low)) return rows[s.mode]
  return pulseLanes(s.ground_low, s.ground, s.ground_other)
}
export function pulseLanes(low, keys, other) {
  const labels = rows[2].slice()
  if (low === 1) labels[1] = 'Обод'
  if (keys === 1 || keys === 2) labels[5] = 'Тема'
  if (keys === 2) labels[7] = 'Гармония'
  if (other) labels[6] = ['', 'Перебор', 'Долгий тон', 'Духовой'][other]
  return labels
}
export const lane = (s, row) => (lanes(s)[row] === 'Аккомп.' ? 'Аккомпанемент' : lanes(s)[row])
export const section = (s) =>
  s.ground && !s.overlap ? parts[s.segment] : s.mode === 3
    ? ['Тема', 'Отдаление', 'Возвращение'][s.section]
    : s.mode === 2
      ? ['Основа', 'Ответ', 'Развитие', s.phrase < 4 ? 'Спад' : 'Возврат'][s.section]
      : ['Тема', 'Ответ', 'Контраст', 'Возвращение'][s.section]
export const rangeOf = (s) => (s.mode === 3 ? 16 : 8)
export function chordTones(s) {
  return Array.from({ length: 12 }, (_, i) => s.root + i).filter((n) => hit(s.chord, n % 12))
}
export function chord(s) {
  const intervals = chordTones(s)
    .map((n) => n - s.root)
    .join(',')
  const quality = {
    '0,2,3,7,10': 'm9',
    '0,2,3,5,7,10': 'm11',
    '0,2,4,7,10': '9',
    '0,4,7,10': '7',
    '0,2,4,7,11': 'maj9',
    '0,2,5,7,9': '6/9sus4',
    '0,3,7,10': 'm7',
    '0,4,7,11': 'maj7',
    '0,2,4,7': 'add9',
    '0,4,7,9': '6',
    '0,3,7,11': 'm(maj7)',
    '0,3,5,7': 'm(add11)',
    '0,3,5,7,10': 'm7(add11)',
    '0,5,7,10': '7sus4',
    '0,2,5,7,10': '9sus4',
    '0,2,3,7': 'm(add9)',
    '0,5,7,9': '6sus4',
  }[intervals]
  return quality ? tone(s.root) + quality : chordTones(s).map(tone).join(' · ')
}
export function duration(units) {
  let denominator = 32
  if (!units) return ''
  while (denominator > 1 && units % 2 === 0) {
    units /= 2
    denominator /= 2
  }
  return units + '/' + denominator
}

export function lengths(notes) {
  return [...new Set(notes.map((n) => duration(n.units)).filter(Boolean))].join(' и ')
}

export function primaryRow(slot, preferred) {
  if (lanes(slot)[preferred]) return preferred
  if (slot.sync_at === slot.step + 1) return slot.sync_row
  return (
    slot.choices[0]?.row ??
    slot.notes.find((n) => n.note && n.row !== 4)?.row ??
    slot.notes.find((n) => n.note)?.row ??
    slot.notes[0]?.row ??
    5
  )
}
export function origin(view, s, row) {
  if (s.actual) return view.preview ? 'Расчёт' : 'Исполнено'
  if (s.bar > view.head.bar) return 'Прогноз'
  if (row === 6) return 'Прогноз'
  if (s.mode === 2 && row === 4 && hit(s.bass, s.step)) return 'Прогноз'
  return 'В плане'
}
export function holding(view, slot, row) {
  if (row < 4) return []
  // Long voices cross more bars than the inspector stores. The score has
  // the current held pitches even when their attacks are outside the view.
  if ((slot.mode < 2 && (row === 4 || row === 7)) || (slot.mode === 3 && row === 7)) {
    const low = row === 4
    return (low ? [slot.pedal] : [slot.held_a, slot.held_b, slot.held_c])
      .filter((n) => n && !slot.notes.some((t) => t.row === row && t.note === n))
      .map((note) => ({
        note,
        row,
        bus: low ? 0 : 5,
        instrument: low ? 6 : slot.mode === 1 ? 9 : slot.mode === 3 ? 18 : 1,
      }))
  }
  // Duration is what the score requested. Acoustics may have shorter
  // envelopes, longer releases or early dampers. Do not call it a meter.
  const end = indexOf(slot)
  const held = []
  const seen = new Set()
  // The bass, Neon lead and Pulse chords all have a single, changing
  // gesture. Other scores can sustain a second pitch on the same lane.
  const single = row === 4 || (slot.mode === 3 && row === 5) || (slot.mode === 2 && row === 5)
  for (let i = end - 1; i >= Math.max(0, end - 64); i--) {
    const prev = atIndex(view, i)
    if (!prev || prev.mode !== slot.mode) break
    for (const n of prev.notes) {
      if (n.row !== row || seen.has(n.note)) continue
      seen.add(n.note)
      if (prev.elapsed + n.delay + n.seconds > slot.elapsed + slot.preroll + 0.0001)
        held.push({ ...n, from: i })
    }
    if (single && seen.size) break
  }
  return held
}
export function masks(s, row) {
  if (s.mode === 2 && row === 7) return [['Вступление', s.bow | s.comping]]
  if (s.ground_other && row === 6)
    return [['Контур', s.figure_cell], ['Свободно', s.figure_free], ['Итог', s.figure]]
  if (s.ground_low && row === 4) return [['Рисунок', s.bass]]
  if (s.ground && row === 5) return [['Партия', s.harmony]]
  if (row === 6 && s.mode === 0 && s.figure_free)
    return [
      ['Мелодия', s.harmony],
      ['Под нотой', s.figure_free],
      ['Итог', s.figure],
    ]
  if (row === 6 && s.mode >= 2)
    return [
      [s.mode === 2 ? 'Под нотой' : 'Рисунок', s.figure_cell],
      [s.mode === 2 ? 'С басом' : 'Свободно', s.figure_free],
      ['Итог', s.figure],
    ]
  if (s.mode === 2) {
    if (row === 4)
      return [
        ['Основа', s.low_cell],
        ['Фраза', s.low_phrase],
        ['Секвенсор', s.low_seq],
        ['Форма', s.low_form],
        ['Итог', s.bass],
      ]
    if (row === 5)
      return [
        ['Основа', s.keys_cell],
        ['Фраза', s.keys_phrase],
        ['Секвенсор', s.keys_seq],
        ['Форма', s.keys_form],
        ['Итог', s.harmony],
      ]
    if (row === 2)
      return [
        ['Удары', s.hats],
        ['Открытие', s.open_req],
        ['Акценты', s.accent],
        ['Открыт', s.open],
      ]
    if (row === 3)
      return [
        ['Барабан до', s.skins_cell],
        ['Шейкер до', s.shaker_cell],
        ['Две руки', s.harmony | s.figure],
        ['Из мотива', s.echo_accents],
        ['Барабан', s.skins],
        ['Шейкер', s.shaker],
      ]
    return row === 0 ? [['Доли', s.drums]] : [['Хлопок', s.backbeat]]
  }
  if (row === 5) return [['Тема', s.harmony]]
  return []
}
function rhythmReason(s, row) {
  const seq = masks(s, row),
    t = s.step
  if (seq.length !== 5) return ''
  if (row === s.sync_row && s.sync_shift && (t + 1 === s.sync_at || t + 1 === s.sync_beat))
    return 'Вступление перенесено с шага ' + s.sync_beat + ' на шаг ' + s.sync_at + '.'
  if (s.mode === 2 && row === 5 && s.tie_from)
    return 'Нота ' + pitch(s.tie_pitch) + ' переходит с шага ' + s.tie_from +
      ' предыдущего такта. На новом аккорде клавиши не повторяют атаку.'
  if (s.mode === 2 && row === 5 && s.tie_step === t + 1)
    return 'Эта нота входит и в следующий аккорд. Держим её через тактовую черту.'
  if (row === 5 && s.keys_rest)
    return 'Клавиши оставляют целый такт басу и ударным. Слышно окончание предыдущей фразы.'
  if (row === 5 && s.response === t + 1)
    return s.turn
      ? 'Нота с шага ' + s.reply + ' смещена к соседнему тону.'
      : s.notes.filter((n) => n.row === 5).length > 1
        ? 'Клавиши повторяют аккорд с шага ' + s.reply + ' тише, сохраняя расположение голосов.'
        : 'Повторяется верхняя нота шага ' + s.reply + '.'
  if (s.history && hit(seq[4][1] ^ seq[3][1], t))
    return 'Так уже начинался другой трек. Память вступлений изменила ответ.'
  if (s.overlap && hit(seq[4][1] ^ seq[3][1], t))
    return 'Переход оставляет место для входящего трека.'
  if (hit(seq[3][1] ^ seq[2][1], t))
    return s.low_only
      ? 'В этой части фразы клавиши уступают место басу.'
      : 'Форма фразы меняет этот шаг после секвенсора.'
  if (hit(seq[2][1] ^ seq[1][1], t))
    return [
      'Основной рисунок остаётся на месте.',
      'Секвенсор распределяет удары баса по равномерному циклу.',
      'Во второй части такта клавиши сдвинуты на одну шестнадцатую.',
      'Секвенсор растягивает ритм баса во второй половине такта.',
    ][(row === 4 ? s.low_program : s.form) % 4]
  if (hit(seq[1][1] ^ seq[0][1], t))
    return (
      'Рисунок изменился в такте ' + (1 + ((row === 4 ? s.age_low : s.age_high) % 8)) + ' из 8.'
    )
  return ''
}
export function supportPhrase(s) {
  const inside = s.notes.find((n) => n.row === 6)
  const source = pitch(s.reply_key) + ' с шага ' + s.reply_from
  const entry = 'Под ней на шаге ' + s.reply_target + ' вступает ' + pitch(inside.note) + '.'
  let bass = ''
  if (s.reply_low) {
    const low = pitch(s.reply_low)
    bass = !s.reply_low_at
      ? ' Бас продолжает ' + low + ' из предыдущего такта.'
      : s.reply_low_at === s.reply_target
        ? ' Бас ' + low + ' вступает вместе с подголоском.'
        : ' Басовая опора — ' + low + ' с шага ' + s.reply_low_at + '.'
  }
  const next = s.reply_next ? ' Следующая нота мелодии ' + pitch(s.reply_next) + ' остаётся свободной.' : ''
  return (s.mode === 2 ? 'Клавиши держат ноту ' : 'Мелодия держит ноту ') +
    source + '. ' + entry + bass + next
}

export function lineSource(s) {
  return pitch(s.line_pitch) + ' с шага ' + s.line_at +
    (s.line_prior ? ' такта ' + (s.bar - 1) : '')
}

export function stringsPhrase(s) {
  const voices = [s.held_a, s.held_b, s.held_c].filter(Boolean)
  const prev = [s.voicing.prev_low, s.voicing.prev_mid, s.voicing.prev_high]
  const kept = voices.filter((p) => prev.includes(p))
  const focus = s.line_pitch
  const tones = voices.map(pitch).join(' · ')
  const line = focus
    ? ' У мелодии ' + lineSource(s) + '. ' + (voices.includes(focus)
        ? 'В унисоне струна звучит мягче.'
        : 'Струны оставляют эту высоту мелодии.')
    : ' В этом такте мелодия молчит.'
  return 'Струны держат ' + tones + '.' + line +
    (kept.length ? ' Без новой атаки — ' + kept.map(pitch).join(' · ') + '.' : '')
}

function figureReason(s) {
  if (s.ground_other) {
    if (hit(s.occupied_figure, s.step))
      return hit(s.figure_free, s.step)
        ? 'В этом регистре нет свободного тона. Приоритет у занятых нот и ближайшего вступления темы.'
        : 'Клавиши занимают этот шаг. Вторая атака убрана.'
    if (s.figure_return)
      return 'Отражение ' + pitch(s.figure_pitch) + ' с шага ' + s.figure_origin +
        (s.step < 3 ? ' предыдущего такта' : '') + '. Задержка в три шестнадцатых переносит звук в другой канал.'
    if (s.ground_other === 2)
      return s.figure ? 'Вместе с высокой нотой щипок не повторяется. Обе партии берут высоту из общего рисунка.' : 'Нового вступления в этом такте нет.'
    if (!s.figure) return 'На протяжении такта эта партия молчит.'
    if (s.ground_other === 3)
      return 'Духовой получает собственные места для вдоха. Прежде чем взять ноту, он учитывает удерживаемые клавиши.'
    return 'Перебор сохраняет пульсацию в паузах темы. Нотам, занятым другим голосом, секвенсор ищет замену.'
  }
  if (s.mode === 0)
    return 'Внутри долгой ноты выбрано одно касание. Приоритет у доли, которую мелодия взяла заранее.'
  if (s.mode === 2) {
    if (s.wait_from || s.edit === 2 || s.edit === 3)
      return 'Подголосок оставляет окончание темы клавишам.'
    if (hit(s.harmony, s.step)) return 'Здесь вступают клавиши. Подголосок ждёт, пока прозвучит верхняя нота.'
    if (!s.figure_limit) return 'Здесь подголосок молчит. В этой части фразы нет второго вступления.'
    if (!hit(s.figure_cell, s.step))
      return 'Подголосок может войти только на акцент под уже звучащей нотой клавиш.'
    if (!hit(s.figure_free, s.step))
      return 'Для этой ноты нужна басовая опора и время до снятия клавиш.'
    if (hit(s.occupied_figure, s.step))
      return 'Между басом и мелодией нет свободного созвучия. Следующую ноту мелодии оставляем клавишам.'
    if (!hit(s.figure, s.step))
      return 'Для подголоска выбран шаг ' + s.reply_target + '. Учитываются бас, доля и длительность общей части нот.'
    return supportPhrase(s)
  }
  if (!s.figure_cell)
    return s.mode === 3 && s.section === 1
      ? 'В средней части цикла арпеджиатор молчит все 16 тактов.'
      : 'В этом такте форма оставляет место для основной темы.'
  if (!hit(s.figure_cell, s.step)) return 'В рисунке второй партии на этом шаге нет вступления.'
  if (!hit(s.figure_free, s.step)) {
    if (hit(s.harmony, s.step)) return 'Здесь вступает тема. Одновременная атака исключена.'
    return s.step && hit(s.harmony, s.step - 1)
      ? 'На предыдущем шаге вступила тема. Арпеджио оставляет время для её атаки.'
      : 'На следующем шаге вступает тема. Перед ней оставлен свободный шаг.'
  }
  if (!hit(s.figure, s.step)) {
    const before = s.figure & ((1 << s.step) - 1)
    const count = before.toString(2).replaceAll('0', '').length
    if (count >= s.figure_limit)
      return 'Лимит вступлений за такт уже выбран (' + s.figure_limit + ').'
    return 'Между двумя вступлениями этой партии нужны минимум два свободных шага.'
  }
  return (
    'Шаг свободен от атаки ' +
    (s.mode === 3 ? 'темы' : 'клавиш') +
    '. Лимит вступлений за такт — ' +
    s.figure_limit +
    '.'
  )
}
export function whyRank(r, s) {
  const goal = pitch(r.goal),
    chosen = pitch(r.pitch)
  const matches = () =>
    r.goal === r.pitch
      ? 'Нота ' + goal + ' есть в аккорде.'
      : hit(s.chord, r.goal % 12)
        ? 'Цель мотива — ' + goal + '.'
        : 'В аккорде нет ' + goal + '.'
  const anchor = r.previous ? pitch(r.previous) : ''
  const tied = r.other && Math.abs(r.other - r.goal) === Math.abs(r.pitch - r.goal)
  if (r.kind === 19) {
    if (s.answer_bar) return 'Возврат из такта ' + (s.bar - s.movement_at + s.answer_bar - 1) +
      ', шаг ' + (s.step + 1) + '. Сохраняются ' + chosen + ' и длительность первой фразы.'
    if (hit(s.joined_notes, s.step))
      return 'Две восьмые на ' + chosen + ' связаны. На второй слышно продолжение без новой атаки.'
    if (s.notes.some(n => n.row === r.row && n.art === 7))
      return 'После паузы тот же рисунок звучит выше и мягче. Выбрана ' + chosen + '.'
    if ((r.pitch - s.root) % 12 === 8)
      return 'Переходная нота ' + chosen + ' подводит к ответу. Соседний тон отпущен заранее.'
    return 'Рисунок над басом ' + pitch(s.root) + ' задаёт ' + chosen + '. Если высота занята, на этом шаге будет пауза.'
  }
  if (r.kind === 20 && s.notes.some(n => n.row === r.row && n.art === 6))
    return 'Затакт на ' + chosen + ' продолжается поверх возвращения темы. Это октава от ' + pitch(r.original) + '.'
  if (r.kind === 20) return 'Долгий голос подхватывает ' + pitch(r.original) +
    ' на октаву выше. Вместо двух щипков звучит ' + chosen + '.'
  if (r.kind === 17 || r.kind === 18) {
    const borrowed = s.answer_bar && r.row === 5
      ? 'Возврат из такта ' + (s.bar - s.movement_at + s.answer_bar - 1) + ', шаг ' + (s.step + 1) + '. '
      : ''
    const cause = r.kind === 18
      ? 'Опорная нота фразы. '
      : r.previous ? 'Продолжение от ' + anchor + '. ' : 'Начало фразы. '
    return borrowed + cause + (r.pitch === r.goal
      ? 'Цель ' + chosen + ' свободна и входит в созвучие.'
      : 'Цель ' + goal + '. Из свободных тонов аккорда лучше всего подходит ' + chosen + '.') +
      (r.blocks ? ' Исключено занятое или слишком близкое положение.' : '')
  }
  if (r.kind === 1) {
    if (!s.line_pitch)
      return 'Регистр арпеджио задаёт аккорд. Цель рисунка — ' +
        goal + ', выбран ближайший по оценке ход к ' + chosen + '.'
    const lead = lineSource(s)
    if (s.line_seconds > 0)
      return 'Пока звучит ' + lead + ', арпеджио берёт ' + chosen + ' ниже темы.' +
        ' Вверху остаётся место для мелодии.'
    const direction = s.line_motion > 0 ? 'вверх' : 'вниз'
    return 'После ' + lead + ' у темы пауза. Арпеджио отвечает нотой ' + chosen +
      (s.line_motion ? ' с учётом последнего хода ' + direction : ' в регистре темы') + '.'
  }
  if (r.kind === 3) {
    if (r.pitch === r.goal && r.goal === r.previous)
      return (
        'Контур мотива вернулся к опорной ноте ' +
        anchor +
        '. Она есть в аккорде. Сдвигать её по высоте не нужно.'
      )
    if (r.pitch === r.goal) {
      const gap = Math.abs(r.pitch - r.previous)
      const units = gap > 10 && gap < 15 ? 0 : gap % 10
      const step =
        gap === 12
          ? 'октаву'
          : gap + (units === 1 ? ' полутон' : units >= 2 && units <= 4 ? ' полутона' : ' полутонов')
      return (
        'Цель мотива ' +
        goal +
        ' есть в аккорде. От опоры ' +
        anchor +
        ' мелодия идёт на ' +
        step +
        (r.pitch > r.previous ? ' вверх.' : ' вниз.')
      )
    }
    if (tied && r.price < r.cost && Math.abs(r.pitch - r.previous) < Math.abs(r.other - r.previous))
      return (
        matches() +
        ' ' +
        chosen +
        ' и ' +
        pitch(r.other) +
        ' равноудалены от цели. ' +
        chosen +
        ' ближе к опоре ' +
        anchor +
        '.'
      )
    return (
      matches() +
      ' Выбрана ' +
      chosen +
      '. Учитываются отклонение от цели и ход от опоры ' +
      anchor +
      '.'
    )
  }
  if (r.kind === 4)
    return (
      'Верхний голос отвечает на ' +
      anchor +
      '. Цель — ' +
      goal +
      '. Выбрана ' +
      chosen +
      '. Учитываются цель темы, длина хода и повтор высоты.'
    )
  if (r.kind === 5)
    return (
      'Мотив поворачивает от ' +
      anchor +
      ' к ' +
      goal +
      '. Повтор исключён, соседний тон должен быть не дальше пяти полутонов.'
    )
  if (r.kind === 15) return supportPhrase(s)
  if (r.kind === 13 || r.kind === 14 || r.kind === 16) {
    const origin = r.borrowed
      ? 'Взята нота ' +
        pitch(r.original) +
        ' из такта ' +
        (s.bar - s.movement_at + s.home_bar - 1 + Math.floor((r.borrowed - 1) / 16)) +
        ', шаг ' +
        (1 + ((r.borrowed - 1) % 16)) +
        '. '
      : s.mode === 0 && s.edit === 4 && s.home_bar
        ? 'В такте ' +
          (s.bar - s.movement_at + s.home_bar - 1) +
          ' на этом месте звучала ' +
          pitch(r.original) +
          '. '
        : ''
    if (r.kind === 16)
      return origin + 'От ' + anchor + ' мелодия ' +
        (r.previous === r.pitch ? 'остаётся на той же высоте.' : 'идёт к ' + chosen + '.') +
        (r.landing ? ' При выборе учтён бас ' + pitch(r.landing) + '.' : '')
    const start =
      r.kind === 13
        ? (anchor ? 'После ' + anchor + ' фраза начинается с ' : 'Фраза начинается с ') +
          chosen +
          '. Учтено продолжение всей фразы.'
        : 'От ' +
          anchor +
          ' к ' +
          chosen +
          '. ' +
          (r.interval === 0
            ? 'В рисунке здесь повтор.'
            : 'Рисунок ведёт ' + (r.interval > 0 ? 'вверх' : 'вниз') + '.')
    const exit = r.landing ? ' Следующая опора — ' + pitch(r.landing) + '.' : ''
    const hold = r.hold
      ? hit(r.hold, r.pitch % 12)
        ? ' Нота входит в оба аккорда, её можно протянуть через тактовую черту.'
        : ' Перед сменой аккорда ноту придётся отпустить.'
      : ''
    return origin + start + exit + hold
  }
  if (r.kind === 11 || r.kind === 12) {
    const sourceBar = s.bar - s.movement_at + s.home_bar
    const motion = r.interval > 0 ? 'вверх' : r.interval < 0 ? 'вниз' : 'на месте'
    const approach =
      r.kind === 12
        ? 'В ответе мелодия пробует пойти в обратную сторону.'
        : 'Голос берёт направление из темы.'
    const movement =
      r.interval === 0
        ? 'Сохраняется цель повторить ' + anchor + '.'
        : 'От ' + anchor + ' ищем ход ' + motion + '.'
    return (
      'Во втором такте мотива (такт ' +
      sourceBar +
      ') звучала ' +
      pitch(r.original) +
      '. ' +
      approach +
      ' ' +
      movement +
      ' Выбрана ' +
      chosen +
      (r.landing ? '. Учтён выход к ' + pitch(r.landing) + '.' : '. Сохранён ритм второго такта.')
    )
  }
  if (r.kind === 10)
    return (
      'Между ' +
      anchor +
      ' и ' +
      goal +
      ' оставлен проходящий тон ' +
      chosen +
      '. Обе опоры известны. Слабый шаг связывает их без скачка.'
    )
  if (r.kind === 9) {
    const source =
      'В такте ' + (s.bar - s.movement_at + s.home_bar - 1 + Number(r.borrowed > 16)) +
      (r.borrowed ? ', шаг ' + (1 + ((r.borrowed - 1) % 16)) + ',' : '') + ' звучала ' + anchor + '. '
    const repeat =
      s.edit === 3
        ? 'Здесь возвращается отложенное окончание. '
        : s.postponed_step && s.edit === 2
          ? 'Остаётся начало фразы. Окончание из второго такта отложено. '
        : r.goal !== r.previous
          ? 'Вариант окончания ведёт к ' + goal + '. '
          : ''
    return (
      source +
      repeat +
      (r.pitch === r.previous
        ? 'Нота входит в ' + chord(s) + '.'
        : 'На новом аккорде выбран ближайший к цели тон ' + chosen + '.')
    )
  }
  if (r.kind === 6)
    return (
      'Цель темы — ' +
      goal +
      '. ' +
      (r.previous
        ? r.previous === r.goal
          ? 'Повторное касание записано в самой теме. Штрафа за него нет.'
          : 'Повтор ' + anchor + ' добавил бы восемь баллов к оценке.'
        : 'Это первая нота темы в этой части. Движок берёт ближайший тон текущего аккорда.')
    )
  return (
    'Мелодия направлена к ' +
    goal +
    '. ' +
    (r.kind === 8
      ? 'В конце фразы предпочтение получают основной тон и направляющая нота аккорда.'
      : anchor
        ? 'Движение отсчитывается от последней сыгранной ноты ' + anchor + '.'
        : 'Это первая нота линии. До неё учитывается только гармония.') +
    (r.landing ? ' Впереди возвращение темы от ' + pitch(r.landing) + '.' : '')
  )
}
export function explain(s, row) {
  const t = s.step,
    notes = s.notes.filter((n) => n.row === row),
    active = notes.length > 0
  const pick = s.choices.find((r) => r.row === row)
  if (s.mode === 2 && row === 7 && !s.bow) {
    if (!s.comping) return 'Нового аккорда нет. Остаётся место для основной фразы.'
    if (!active) return 'Клавиши берут аккорд на шаге ' + (1 + Math.log2(s.comping)) + '.'
    const together = s.notes.filter((n) => n.row >= 4)
    const pitches = [...new Set(together.map((n) => n.note))].sort((a, b) => a - b)
    const degrees = new Set(pitches.map((n) => n % 12))
    return 'Вместе с ' + pitch(s.grip_lead) + ' звучат ' +
      notes.map((n) => pitch(n.note)).join(' · ') + '. На этом шаге ' +
      degrees.size + (degrees.size === 3 || degrees.size === 4 ? ' разные ступени' : ' разных ступеней') +
      '. Общие ноты остаются в близком регистре. Подвижные голоса оставляют место мелодии и басу.'
  }
  if (s.ground === 2 && !s.overlap) {
    if (row === 7) return active
      ? 'Один смычок тянет ' + pitch(notes[0].note) + ' над парой тактов. Долгий голос в это время молчит.'
      : s.bow ? 'Струна вступает после первого щипка.' : 'Нового вступления струны здесь нет.'
    if (row === 6) return pick ? whyRank(pick, s) : active
      ? 'Один из акцентов рисунка звучит дольше.'
      : 'Долгий голос может заменить только заранее выбранный акцент темы.'
    if (row === 5 && !active && t >= 2 && hit(s.joined_notes, t - 2))
      return 'Вторая восьмая связана с нотой на шаге ' + (t - 1) + '. Повторного щипка нет.'
    if (row === 5 && !active && hit(s.figure | (s.figure << 2), t))
      return 'Щипок уступает место долгому голосу. Следующая восьмая остаётся свободной.'
    if (row === 5 && !s.harmony && !s.drums)
      return 'Здесь затихает последняя нота предыдущего такта. Нового щипка нет.'
    if (row === 0) return active
      ? 'Бочка отмечает опору двухтакта. Бас освобождает ей место.'
      : s.drums ? 'Этот шаг между ударами бочки.' : 'Бочка пропускает такт. Пульсацию держит бас.'
    if (row === 1) return active ? 'Хлопок на третьей доле сохраняет медленный счёт.' :
      s.backbeat ? 'В такте один хлопок на третьей доле.' : 'По плану двухтакта здесь нет хлопка.'
  }
  if (s.mode === 2 && row === 7)
    return active
      ? 'В этом такте есть место для ' + (notes.length > 1 ? 'двух струнных голосов' : 'одного струнного голоса') +
        '. Удержание проверено по всем нотам темы и перебора.'
      : s.bow ? 'Струны вступают на свободном шаге между атаками темы и перебора.'
        : 'Струны не вступают. Для них нужны подъём или возвращение темы и свободные ноты созвучия.'
  if (s.ground && row === 5)
    return pick ? whyRank(pick, s) : s.harmony
      ? 'Новое вступление темы на этом шаге не запланировано.'
      : 'В этом такте голос оставляет место ритмической основе.'
  if (s.ground_low === 3 && row === 4 && active) {
    const playing = 'Бас берёт ' + pitch(notes[0].note) + '. '
    if (s.bass_rule === 19) return playing + 'Основной тон поддерживает бочку в выбранном регистре.'
    if (s.bass_rule === 20) return playing + 'Нона из текущего аккорда продолжает синкопированный рисунок.'
    if (s.bass_rule === 21) return playing + 'Из опорных тонов выбран подход к следующему басу.'
    return playing + 'Нота аккорда продолжает двухтактовую басовую фразу.'
  }
  if (s.ground_low === 3 && row === 2 && active)
    return s.aperture > 0.24
      ? (hit(s.open, t) ? 'Открытая тарелка' : 'Удар по краю тарелки') + ' на слабой части доли. Следующий удар закрывает хэт.'
      : t % 2 ? 'Тихий ответ между основными восьмыми.' : 'Короткий удар с закрытой педалью подчёркивает долю.'
  if (s.ground_low && row === 4)
    return active
      ? (notes[0].units === 64 ? 'Бас держит опору в течение двух тактов.' :
        notes[0].units === 52 ? 'Бас освобождает струну перед подхватом на 11-м шаге следующего такта.' :
        'Бас берёт ' + pitch(notes[0].note) + ' из текущего созвучия на шаге ' + (t + 1) + '.')
      : 'На этом шаге новая басовая атака не нужна.'
  if (s.ground_low && row === 1) {
    if (!s.backbeat) return 'В этом такте ответного удара нет.'
    if (s.backbeat === 0x100) return 'Удар на третьей доле сохраняет медленный шаг ломаного рисунка.'
    if (s.backbeat === 0x7410) return 'Перед возвратом темы несколько коротких ударов подводят к паузе и затакту клавиш.'
    return 'Ответные удары в этом такте приходятся на шаги ' +
      Array.from({ length: 16 }, (_, i) => hit(s.backbeat, i) ? i + 1 : 0).filter(Boolean).join(', ') + '.'
  }
  if (row === 6 && s.mode >= 2) {
    if (s.mode === 3 && hit(s.occupied_figure, s.step))
      return s.line_seconds > 0
        ? 'Ещё звучит ' + lineSource(s) + '. Под ней нет свободного созвучного хода для арпеджио. Шаг оставлен пустым.'
        : 'В пределах хода свободной ноты нет. Здесь осталась пауза.'
    return active && pick ? whyRank(pick, s) : figureReason(s)
  }
  if (s.mode === 2) {
    if (row === 0 && s.drums !== 0x1111) {
      const grid = Array.from({ length: 16 }, (_, i) => i)
        .filter((i) => hit(s.drums, i))
        .map((i) => i + 1)
      if (!grid.length)
        return 'В этом такте бочка молчит. Свободное место остаётся басу и созвучиям.'
      return (
        (active
          ? t % 4
            ? 'Смещённый удар приходится между долями.'
            : 'Бочка подчёркивает опорную долю.'
          : 'В разреженном рисунке на этом шаге пауза.') +
        ' Шаги бочки в такте — ' +
        grid.join(', ') +
        '.'
      )
    }
    if (row === 0)
      return t % 4
        ? 'Бочка держит четыре ровные доли. Этот шаг лежит между ними.'
        : s.sparse
          ? 'Бочка сохраняет пульс в разреженной части. Сила зависит от доли.'
          : 'Бочка играет на шагах 1, 5, 9 и 13. ' +
            (t === 0
              ? 'Первая доля задаёт начало такта.'
              : 'Это доля ' + (1 + t / 4) + ' из четырёх.')
    if (row === 1)
      return (
        (s.deck_low === 0
          ? 'В минимале второй ударный голос подчёркивает слабую долю.'
          : s.sparse
            ? 'На спаде ритм хлопков становится реже.'
            : 'Хлопок поддерживает слабые доли.') +
        (s.backbeat
          ? ' Его шаги в этом такте — ' +
            [5, 13].filter((i) => hit(s.backbeat, i - 1)).join(' и ') +
            '.'
          : ' Этот такт без хлопка.')
      )
    if (row === 2) {
      if (!active)
        return s.age_low % 8 === 7 && t >= 12
          ? 'В последней четверти фразы хэты сняты.'
          : 'На этом шаге в сетке хэта нет удара.'
      if (s.sync_at === t + 1)
        return 'На этом шаге начинается синкопа. Хэт звучит тише, чтобы оставить место акценту.'
      if (hit(s.open, t))
        return s.aperture > 0.65
          ? 'На слабой части доли нет конкурирующего акцента. Педаль отпущена, и открытый хэт звучит дольше.'
          : 'Хэт приоткрыт. Педаль сокращает хвост, чтобы оставить место следующему удару.'
      if (hit(s.accent, t))
        return 'На шаге уже есть другой акцент. Хэт остаётся закрытым и звучит тише.'
      return 'Хэт поддерживает ритм между долями. Рисунок не требует открытия на этом шаге.'
    }
    if (row === 3) {
      if (active && hit(s.echo_accents, t))
        return (s.palm ? 'Ладонь глушит удар. ' : hit(s.skins, t) ? 'Открытый удар. ' : 'Шейкер. ') +
          'Этот акцент продолжает ритм мотива. Обе руки на этом шаге свободны от новых атак.'
      if (active)
        return hit(s.skins, t)
          ? s.palm
            ? 'Ладонь глушит удар. Он заканчивается раньше открытого звука барабана.'
            : 'Открытый удар из двухтактового рисунка. Здесь свободны обе партии клавиш.'
          : 'Шейкер заполняет свободное место в ритме.' +
              (hit(s.bass, t) ? ' Бас подчёркивает этот удар.' : '')
      if (s.sparse || s.age_low % 8 === 7 || s.energy <= 0.28)
        return 'В конце фразы, при низкой энергии или на спаде эта партия молчит.'
      if (hit(s.skins_cell | s.shaker_cell, t) && hit(s.harmony | s.figure, t))
        return 'Удар совпадал с началом клавишной ноты. Секвенсор убрал его.'
      if (hit(s.skins_cell | s.shaker_cell, t))
        return 'Этот удар уступил место другим акцентам на общей сетке.'
      return 'Двухтактовый рисунок оставил на этом шаге паузу.'
    }
    if (row === 5 && t + 1 === s.omitted)
      return 'В этом месте тема обрывается перед последней нотой. Её окончание отложено на два такта.'
    if (!active) return rhythmReason(s, row) || 'На этом шаге в рисунке партии нет новой атаки.'
    if (row === 4) {
      if (s.join_from)
        return 'Бас подхватывает ' + pitch(s.join_pitch) + ' с шага ' + s.join_from +
          ' в нижнем регистре. На этом же басовом шаге звучит ' + pitch(notes[0].note) + '.'
      const reason = [
        '',
        'Затакт перед новым тактом. Бас поднимается от ' + pitch(s.root) + ' на октаву.',
        'Короткий затакт поднимает бас на квинту.',
        'Проходящая нота на квинту выше основы ' + pitch(s.root) + '.',
        'В этом варианте рисунка на одиннадцатом шаге бас поднимается на октаву.',
        'Первое вступление баса в такте на основном тоне аккорда ' + chord(s) + '.',
        'Бас возвращается к основному тону ' +
          pitch(s.root) +
          '. Длина зависит от расстояния до следующего удара.',
        'Форма даёт басу отдельную фразу. Он держит основу и на одиннадцатом шаге берёт квинту.',
        'Во второй половине ответа бас подхватывает опорный голос аккорда ' + chord(s) + '.',
        'На подъёме бас берёт верхний тон аккорда в затакте к следующей фразе.',
        'Бас подхватывает пропущенное окончание темы в нижнем регистре с учётом аккорда ' +
          chord(s) +
          '.',
        'На следующем аккорде опорой станет ' +
          pitch(s.arrival) +
          '. Здесь бас подводит к ней на расстояние одного или двух полутонов.',
        'В ответ на основной тон бас выбирает терцию или квинту текущего аккорда.',
        'Короткий октавный ответ баса оставляет место хлопку.',
        'Вторая нота баса под длинным аккордом поднимается на квинту.',
        'Бас отвечает в нижнем регистре. Он повторяет ноту клавиш из такта ' +
          (s.bar - s.movement_at + s.home_bar - 1) + ', шаг ' + s.bass_from +
          '. Ритм баса остаётся прежним.',
        'Октавный скачок оставлен для другого такта. Бас сохраняет свой удар на основном тоне.',
        'Бас подхватывает среднюю ноту мотива из такта ' +
          (s.bar - s.movement_at + s.home_bar - 1) + ', шаг ' + s.bass_from +
          '. Сохраняется направление обоих ходов.',
      ][s.bass_rule]
      return !s.bass_from && hit(s.bass_pickups, t) ? 'Бас добавляет тихий подхват. ' + reason : reason
    }
    if (pick) return whyRank(pick, s)
    if (s.response === t + 1) return rhythmReason(s, row)
    if (s.ordinal === 1) {
      if (notes.length === 1) return 'Одна нота намечает первое созвучие такта.'
      if (notes.length === 2)
        return 'Из первого аккорда оставлены два голоса. Третья нота уступает место басу и ответу.'
      return 'Это первое созвучие такта. Движок переставил три голоса аккорда вместе, чтобы сохранить общие ноты и избежать резкого скачка.'
    }
    return (
      'Ответ ' +
      (s.ordinal - 1) +
      ' внутри рисунка. ' +
      (notes.length === 3
        ? 'Возвращается расстановка трёх голосов.'
        : 'Остаётся часть исходного созвучия.')
    )
  }
  if (s.mode === 3) {
    if (row === 7 && s.held_at) {
      const move = pitch(s.held_from) + ' → ' + pitch(s.held_to)
      if (s.step + 1 === s.held_at)
        return (
          'Разрешение ' +
          move +
          '. Меняется один голос. Бас и остальные ноты продолжаются без повторной атаки.'
        )
      if (!s.step)
        return (
          'В новый аккорд переходит ' +
          pitch(s.held_from) +
          ' из предыдущего. Её не берут заново. На шаге ' +
          s.held_at +
          ' прозвучит ' +
          pitch(s.held_to) +
          '.'
        )
    }
    if (row === 7 && (s.tie_a || s.tie_b || s.tie_c)) {
      const held = [s.tie_a, s.tie_b, s.tie_c].filter(Boolean).map(pitch).join(' · ')
      return 'Общие ноты звучат без новой атаки — ' + held + '. Сохраняются фаза и огибающая.'
    }
    if (row === 5 && !active)
      return s.section === 1 && s.phrase < 13
        ? 'В этой части цикла тема отступает до четырнадцатого такта.'
        : 'На этом шаге шестнадцатитактовой темы оставлена пауза.'
    if (pick) return whyRank(pick, s)
    if (!active) return 'Новая опора входит в начале каждой пары тактов. Этот шаг внутри пары.'
    if (row === 4)
      return 'Бас ставит основной тон в нижний регистр. Гармония меняется раз в два такта.'
    return s.transposed
      ? 'В отдалённой части верхний голос поднят на октаву. Два нижних остаются на месте.'
      : 'Начало двухтактового созвучия. При выборе расположения голосов учитываются предыдущий аккорд и высота темы.'
  }
  if (row === 5) {
    if (!s.lead)
      return s.intro
        ? 'Идёт вступление. До входа мелодических партий осталось тактов, включая этот — ' +
            s.intro +
            '.'
        : 'Из доступных инструментов для этой сцены не назначен мелодический голос.'
    if (!active) return 'В мелодической фразе здесь нет новой ноты.'
    if (s.lead_rule === 2)
      return 'Это точное возвращение ноты из начала фразы. Текущий аккорд позволяет её повторить.'
    if (pick) return whyRank(pick, s)
  }
  if (row === 6) {
    if (active && pick) return whyRank(pick, s)
    if (hit(s.occupied_figure, t))
      return 'В этом регистре нет свободной ноты между басом, струнами и мелодией.'
    return [
      'Мелодический состав ещё не вступил.',
      'В этом составе нет отдельной партии сопровождения.',
      'В разреженной части сопровождение молчит.',
      'Во втором такте пары клавиши оставляют место окончанию фразы.',
      'Клавиши поддержат ' + pitch(s.reply_key) + ' на шаге ' + s.reply_target + '.',
      s.harmony ? 'До снятия ноты слишком мало времени для второго голоса.' : 'Мелодия молчит. Клавиши сохраняют паузу.',
      'Свободного созвучия под мелодией нет.',
    ][s.backing_rule]
  }
  if (row === 7 && s.line_pitch && s.held_a) return stringsPhrase(s)
  if (row === 7 || row === 4)
    return active
      ? row === 4
        ? s.mode === 1
          ? 'Бас держит тональность сна на одной ноте, пока она входит в аккорд.'
          : 'Низкая опора по основному тону аккорда.'
        : 'Длинный голос лежит между басом и мелодией. Партия учитывает соседние аккорды.'
      : 'Длинные голоса могут проходить через границу такта без нового вступления.'
  return ''
}
export { rhythmReason, figureReason }

export const actions = ['', 'Тема', 'Ответ', 'Подъём', 'Разрежение', 'Возврат']
export const places = [
  '',
  'Вступление',
  'Развитие',
  'Контраст',
  'Реприза',
  'Окончание',
  'Переход',
  'До передачи клавиш',
]
export function advanceReason(current, next, currentMasks, nextMasks) {
  if (!next)
    return 'Дальше видимого участка ещё нет расчёта. Вернитесь к текущему такту, чтобы увидеть продолжение.'
  if (current.mode !== next.mode)
    return 'С первой доли вступает другая партитура. Движок дождался границы такта, пока менялись параметры режима.'
  if (next.requested && next.mode !== 2)
    return 'Запрошена новая вариация. На первой доле начинается новая фраза.'
  const why = []
  if (current.mode === 2) {
    if (next.overlap === 1)
      why.push(
        'Начинается переход к треку «' +
          styles[next.next_style - 1] +
          '» длиной ' +
          next.blend +
          ' такт' +
          (next.blend === 4 ? 'а' : 'ов') +
          '.',
      )
    else if (!next.overlap && current.overlap)
      why.push('Переход завершён. Все партии уже ведёт входящий трек.')
    else if (next.overlap && next.owners !== current.owners) {
      const changed = ['бас', 'клавиши', 'подголосок'].filter((_, i) =>
        hit(next.owners ^ current.owners, i),
      )
      why.push(
        'Входящий трек принимает ' +
          changed.join(' и ') +
          '. Остальные партии остаются на своих местах.',
      )
    }
    if (next.pivot === 2 && current.pivot !== 2)
      why.push('Между треками появляется связующий аккорд.')
  }
  if (next.path_action && next.path_action !== current.path_action && !next.overlap)
    why.push('Фраза переходит к ветке «' + actions[next.path_action] + '».')
  if (next.section !== current.section) why.push('Начинается часть «' + section(next) + '».')
  if (next.chord !== current.chord || next.root !== current.root)
    why.push('Гармония меняется с ' + chord(current) + ' на ' + chord(next) + '.')
  if (!why.length) {
    if (current.mode === 3 && next.sustain === 0)
      why.push('Второй такт пары сохраняет ' + chord(current) + ' без повторной атаки аккорда.')
    else if (current.intro && !next.intro)
      why.push('Вступление заканчивается. Мелодические партии получают свои места.')
    else why.push('Гармония ' + chord(current) + ' сохраняется.')
  }
  if (why.length < 2 && next.section === current.section && next.phrase === 0)
    why.push('Начинается новая фраза.')
  const changes = lanes(next)
    .map((name, row) =>
      name && currentMasks && nextMasks && currentMasks[row] !== nextMasks[row]
        ? name.toLowerCase()
        : null,
    )
    .filter(Boolean)
  if (why.length < 2 && changes.length)
    why.push(
      changes.length === 1
        ? 'Меняется рисунок партии «' + changes[0] + '».'
        : 'Меняется рисунок партий «' + changes.join('», «') + '».',
    )
  return why.join(' ')
}
