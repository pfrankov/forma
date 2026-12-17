// The map draws the plan and decisions in the trace. It has no music
// clock or random generator of its own. Coordinates are absolute bars.
import { barStart, around, scoreHorizon } from './trace.js'
import {
  pitch,
  chord,
  lane,
  styles,
  changes,
  primaryRow,
  entrance,
  groovePhrase,
  grounds,
  groundPhrase,
  supportPhrase,
  stringsPhrase,
  explain,
} from './decisions.js'
const names = [
  '',
  'Тема',
  'Ответ',
  'Подъём',
  'Вершина',
  'Разрежение',
  'Возврат',
  'Завершение',
  'Сведение',
  'Ожидание',
  'Погружение',
]
const verbs = [
  '',
  'Вступление даёт услышать опорный ритм и интервалы темы.',
  'Меняется окончание фразы. Ритм предыдущей части остаётся ориентиром.',
  'Нажим растёт постепенно. Яркость и длительность меняются внутри тех же партий.',
  'Здесь фраза достигает наибольшего напряжения.',
  'Атак становится меньше. Остаток созвучия слышен дольше.',
  'Возвращается материал начала. Допустимые высоты зависят от текущего аккорда.',
  'Фраза освобождает место для следующего вступления.',
  'Две композиции делят общий пульс. Клавиши, бас и подголосок переходят к следующему треку по очереди.',
  'Фраза оставляет окончание открытым и готовит продолжение.',
  'Постепенно смягчаются верхние частоты. Общие ноты аккордов продолжаются без новой атаки.',
]
const htmlArrow = '<svg aria-hidden="true"><use href="#arrow-next"/></svg>'
const two = (n) => String(n).padStart(2, '0')
const range = (from, to) => (from === to ? String(from) : from + '–' + to)
const top = (slot) =>
  slot.notes.reduce((highest, n) => (n.row === 5 ? Math.max(highest, n.note) : highest), 0)
const limit = (v, a, b) => Math.max(a, Math.min(b, v))
export function outline(view, ref, requested) {
  const anchor = barStart(view, ref.bar)
  if (!anchor?.movement?.length) return
  const first = anchor.bar - anchor.movement_at
  const count = anchor.movement.at(-1).end
  const last = first + count - 1
  const bar = limit(requested ?? ref.bar, first, last)
  let start = first,
    level = anchor.opening_level
  const parts = anchor.movement.map((section, index) => {
    const end = first + section.end - 1
    const part = {
      index,
      role: section.role,
      from: level,
      to: section.level,
      start,
      end,
      name: names[section.role],
    }
    level = part.to
    start = end + 1
    return part
  })
  const part = parts.find((p) => p.end >= bar)
  const hasSamePlan = (s) => s && s.mode === anchor.mode && s.bar - s.movement_at === first
  const known = (n) => {
    const s = barStart(view, n)
    return hasSamePlan(s) ? s : null
  }
  const current = known(bar)
  const line = current && around(view, bar)?.bars.get(bar)
  const home = current?.home_bar || (!current && anchor.home_bar)
  const source = home ? first + home - 1 : null
  const theme = (current || anchor).motifLine
  const phases = []
  for (let i = first; i <= last; i++) {
    const b = known(i)
    if (!b?.actual) continue
    const group = phases.at(-1)
    if (group?.end === i - 1) group.end = i
    else phases.push({ start: i, end: i })
  }
  return { anchor, current, line, bar, first, last, count, part, parts, source, theme, phases }
}

// Only point at an event actually present in this snapshot. A missing
// attack is itself a meaningful decision. Let it win over the drums.
function movingPair(line) {
  if (line[0].mode !== 3) return
  const played = (s) => s.line_pitch && s.notes.some((n) => n.row === 6)
  return line.find((s) => played(s) && s.line_seconds > 0 && !s.line_prior) ??
    line.find((s) => played(s) && !s.line_prior) ?? line.find(played)
}
export function landmark(line) {
  const s = line[0]
  const position = (step, row) => ({ slot: line[step - 1], row })
  if (s.ground === 2 && !s.overlap) {
    const bow = line.find(x => x.notes.some(n => n.row === 7))
    const breath = line.find(x => x.notes.some(n => n.row === 6))
    if (breath) return { slot: breath, row: 6 }
    if (bow) return { slot: bow, row: 7 }
    if (!s.drums && !s.harmony) return position(1, 5)
    const pickup = line.find(x => x.choices.some(r => r.kind === 19 && (r.pitch - s.root) % 12 === 8))
    if (pickup) return { slot: pickup, row: 5 }
  }
  if (s.omitted) return position(s.omitted, 5)
  if (s.answer_at) return position(s.answer_at, 5)
  if (s.held_at) return position(s.held_at, 7)
  if (s.tie_from) return position(1, 5)
  if (s.tie_step) return position(s.tie_step, 5)
  if (s.edit) {
    const voice = line.find((x) => top(x))
    if (voice) return { slot: voice, row: 5 }
  }
  const link = line.find((x) => x.choices.some((r) => r.kind === 10))
  if (link) return { slot: link, row: 5 }
  const ground = line.findLast((x) => x.bass_from)
  if (ground) return { slot: ground, row: 4 }
  const pickup = line.find((x) => x.bass_rule === 11)
  if (pickup) return { slot: pickup, row: 4 }
  if (s.reply_target && s.sync_row !== 5) return position(s.reply_target, 6)
  if (s.sync_at) return position(s.sync_at, s.sync_row)
  const figure = movingPair(line)
  if (figure) return { slot: figure, row: 6 }
  if (s.line_at && s.mode < 2 && (!s.line_prior || s.held_a))
    return s.line_prior ? position(1, 7) : position(s.line_at, 5)
  const slot =
    line.find((x) => x.choices.length) ?? line.find((x) => x.notes.some((n) => n.note)) ?? s
  return { slot, row: primaryRow(slot) }
}
const reason = (f) => {
  const { part: p, anchor: a } = f
  if (a.ground) {
    if (p.role === 1) return groundPhrase(a)
    if (p.role === 9) return 'Перед большой фразой ритм редеет. Последние доли готовят возвращение ансамбля.'
    if (p.role === 6) return 'Два такта возвращают знакомую мелодию. Дальше у неё меняются окончание, регистр и нажим.'
    if (p.role === 5) return 'Бочка звучит реже или замолкает. В середине остаётся место для продолжения темы.'
  }
  if (a.mode === 3) {
    if (p.role === 1)
      return 'Солист задаёт вопрос. Запоминаются его интервалы, время вступлений и паузы.'
    if (p.role === 5)
      return 'Солист и арпеджио умолкают. Верхний голос аккорда уходит на октаву выше.'
    if (p.role === 9)
      return 'Регистр снова сужается. Два касания солиста готовят возвращение вопроса.'
    if (p.role === 6)
      return 'Первый вопрос возвращается с прежними паузами и интонацией. Меняться будет продолжение.'
  }
  if (a.mode === 1) {
    if (p.role === 1) return 'Здесь остаются отдельные ноты с большими промежутками.'
    if (p.role === 5)
      return 'Форма оставляет больше времени для затухания. По мере сеанса мелодия вступает реже.'
    if (p.role === 7)
      return 'Длинные звуки сохраняют опору. Знакомая нота может вернуться на уже отведённом ей шаге.'
  }
  if (a.mode === 0 && p.role === 1)
    return 'Форма запоминает мелодическую фразу и оставляет паузы для ответа.'
  if (a.mode === 2 && p.role === 5)
    return 'Пульс остаётся. У клавиш меньше атак, а у баса появляется место для ответа.'
  return verbs[p.role]
}
export function reading(f) {
  const { current: s, line, part, source, bar, first, theme } = f
  const basic = [label(f.anchor, part), reason(f)]
  if (!s) return basic
  if (s.ground && !s.overlap && s.edit !== 4 && s.edit !== 1) {
    if (s.ground === 2) {
      const {slot, row} = landmark(line)
      if (row === 6 && s.figure) return [part.role === 5 ? 'Затакт к теме' : 'Акцент становится длинной нотой', explain(slot, 6)]
      if (row === 7 && s.comping) return ['Аккорд', explain(slot, 7)]
      if (row === 7 && s.bow) return ['Струна на два такта', explain(slot, 7)]
      if (!s.drums && !s.harmony) return ['Без новой атаки', explain(s, 5)]
      if (part.role === 9) return ['Счёт без бочки', 'Бас держит тонику два такта. Короткие касания и хлопок сохраняют движение.']
      if (part.role === 5) return ['Тихий ответ', 'Тот же рисунок звучит на октаву выше. Бочка и хлопок ушли.']
      if (row === 5 && slot.choices.some(r => r.kind === 19 && (r.pitch - s.root) % 12 === 8))
        return ['Поворот фразы', explain(slot, 5)]
    }
    if (s.ground === 3 && part.role === 5) {
      if (s.harmony && !s.drums && !s.hats)
        return ['Затакт клавиш', 'Верхние ноты темы идут в обратном порядке. На следующем такте вернётся исходное движение.']
      if (!s.bass && !s.harmony && !s.drums)
        return ['Ответ ударных', 'Хэт сохраняет слабые доли. В конце ответа короткая дробь уступит место клавишам.']
      return ['Уходит бас', 'Четверти бочки продолжают счёт, пока редкие аккорды освобождают место для ударных.']
    }
    if (s.ground_other === 3 && s.figure)
      return ['Духовой подхватывает фразу', 'Клавиши очерчивают аккорд. Духовой меняет регистр и ритм, сохраняя интонацию темы.']
    if (s.ground === 1 && !s.harmony && s.figure)
      return ['Перебор с эхом', 'Щипок отзывается через три шестнадцатых. Паузы между нажатиями остаются частью рисунка.']
    if (s.edit === 5)
      return ['Развитие темы', 'Фраза из такта ' + source + ' задаёт направление. Высоты и время вступлений зависят от аккорда и места в разделе.']
    return [grounds[s.ground], reason(f)]
  }
  const ground = line.findLast((x) => x.bass_from)
  if (ground) {
    const links = line.filter((x) => x.bass_from)
    const path = links.map((x) =>
      pitch(theme[x.bass_from - 1]) + ' с шага ' + x.bass_from +
      ' → шаг ' + (x.step + 1) + ' · ' + pitch(x.notes.find((n) => n.row === 4).note)
    )
    return [
      'Бас продолжает тему',
      'Бас подхватывает ' + (links.length > 1 ? 'ход клавиш' : 'ноту клавиш') +
        ' из такта ' + source + '. ' + path.join('. ') + '. Обе верхние партии оставляют такт свободным.',
    ]
  }
  if (s.tie_from)
    return [
      'Продолжение без удара',
      pitch(s.tie_pitch) + ' с шага ' + s.tie_from + ' такта ' + (bar - 1) +
        ' подходит обоим аккордам. Нота длится и на первой доле этого такта.',
    ]
  if (s.tie_step)
    return [
      'Одна нота на два такта',
      'На шаге ' + s.tie_step + ' клавиши берут ' + pitch(top(line[s.tie_step - 1])) +
        '. Эта нота есть и в следующем аккорде, поэтому она продолжится без повторного удара.',
    ]
  if (s.postponed_step && s.edit === 2)
    return [
      'Фраза через тактовую черту',
      'Начальная нота из такта ' + source + ' остаётся. В такте ' + (source + 1) +
        ' на шаге ' + s.postponed_step + ' фраза заканчивалась на ' + pitch(s.postponed_pitch) +
        '. Теперь её окончание отложено до такта ' + (bar + 2) + '.',
    ]
  if (s.omitted) {
    const lost = theme[s.omitted - 1]
    const low = s.low_echo && line[s.low_echo - 1].notes.find((n) => n.row === 4)
    return [
      'Вопрос без окончания',
      'В такте ' +
        source +
        ' на шаге ' +
        s.omitted +
        ' звучала ' +
        pitch(lost) +
        '. Теперь клавиши оставляют там паузу.' +
        (low ? ' Бас отвечает нотой ' + pitch(low.note) + ' на шаге ' + s.low_echo + '.' : '') +
        ' Разрешение запланировано на такт ' +
        (bar + 2) +
        '.',
    ]
  }
  if (s.answer_at) {
    const old = s.postponed_pitch || theme.filter(Boolean).at(-1)
    const now = top(line[s.answer_at - 1])
    return [
      'Ответ через два такта',
      'В такте ' +
        (first + s.wait_from - 1) +
        (s.postponed_step ? ' клавиши отложили окончание фразы ' : ' клавиши пропустили ') +
        pitch(old) +
        '. На шаге ' +
        s.answer_at +
        (old === now
          ? ' она звучит отдельно.'
          : ' звучит ' + pitch(now) + ' с учётом нового аккорда.') +
        ' Остальная часть такта оставлена свободной для других партий.',
    ]
  }
  if (s.held_at)
    return [
      'Задержание',
      pitch(s.held_from) +
        ' продолжается из предыдущего аккорда. На шаге ' +
        s.held_at +
        ' этот голос спускается в ' +
        pitch(s.held_to) +
        '. Остальные ноты звучат без повторной атаки.',
    ]
  if (s.edit === 1)
    return [
      'Начало темы',
      s.mode === 1
        ? 'Высота первой ноты запомнена для возврата.' +
          (s.held_a && s.line_pitch ? ' ' + stringsPhrase(s) : '')
        : 'Ритм вступлений и верхние ноты этой фразы станут ориентиром для возвращения темы.',
    ]
  if (s.edit === 4 || s.edit === 6) {
    if (s.mode === 1)
      return [
        'Знакомая высота',
        'Нота из такта ' +
          source +
          ' есть в текущем аккорде. Она занимает место уже намеченного вступления.',
      ]
    const changed = line.find((x, i) => top(x) !== theme[i] && top(x) && theme[i])
    const change = changed
      ? ' На шаге ' +
        (changed.step + 1) +
        ' вместо ' +
        pitch(theme[changed.step]) +
        ' взята ' +
        pitch(top(changed)) +
        ' под ' +
        chord(s) +
        '.'
      : ' Сохранены и высоты, и паузы.'
    return [
      s.edit === 6 ? 'Повтор мотива' : 'Возвращение темы',
      'Рисунок из такта ' + source + ' звучит снова.' + change,
    ]
  }
  if (s.edit === 5)
    return [
      'Новое окончание',
      'У фразы из такта ' +
        source +
        ' сохранены места вступлений. Движок меняет цель последней ноты и подбирает ближайший тон аккорда.',
    ]
  if (s.overlap)
    return [
      changes[s.junction],
      styles[s.style] +
        ' → ' +
        styles[s.next_style - 1] +
        '. Идёт такт ' +
        s.overlap +
        ' из ' +
        s.blend +
        '. ' +
        reason(f),
    ]
  if (s.wait_from)
    return [
      'Ожидание ответа',
      'В такте ' +
        (first + s.wait_from - 1) +
        ' тема осталась без окончания. Ответ запланирован через два такта.',
    ]
  const event = landmark(line)
  const x = event.slot
  const passing = x.choices.find((r) => r.kind === 10)
  if (passing)
    return [
      'Проходящая нота',
      pitch(passing.previous) +
        ' → ' +
        pitch(passing.pitch) +
        ' → ' +
        pitch(passing.goal) +
        '. На шаге ' +
        (x.step + 1) +
        ' короткая нота соединяет две опоры мелодии.',
    ]
  if (x.bass_rule === 11)
    return [
      'Подход к аккорду',
      'Бас на шаге ' +
        (x.step + 1) +
        ' ведёт к ' +
        pitch(x.arrival) +
        '. До новой опоры остаётся один шаг по высоте.',
    ]
  if (s.sync_at && event.row === s.sync_row)
    return [
      'Синкопа',
      'В партии «' +
        lane(s, s.sync_row) +
        '» нота на шаге ' +
        s.sync_at +
        ' тянется ' +
        (s.sync_beat === 17 ? 'через границу такта.' : 'через долю на шаге ' + s.sync_beat + '.'),
    ]
  if (s.reply_target && event.row === 6)
    return [s.mode === 2 ? 'Одна фраза на три голоса' : 'Под нотой мелодии', supportPhrase(x)]
  if (s.mode === 3 && event.row === 6 && x.line_pitch)
    return [x.line_seconds > 0 ? 'Арпеджио под темой' : 'Ответ в паузе', explain(x, 6)]
  if (s.mode < 2 && s.line_pitch && s.held_a)
    return [s.line_prior ? 'Продолжение через такт' : 'Мелодия и струны', stringsPhrase(s)]
  const thread = x.choices.find((r) => r.kind === 16)
  if (thread)
    return ['Продолжение темы', 'На шаге ' + (x.step + 1) + ' звучит ' + pitch(thread.pitch) +
      '. Ориентир — ' + pitch(thread.original) + ' из такта ' +
      (source + Number(thread.borrowed > 16)) + ', шаг ' + (1 + ((thread.borrowed - 1) % 16)) + '.']
  return basic
}

const label = (s, part) =>
  part.role === 5 && s.mode === 3
    ? 'Отдаление'
    : part.role === 5 && s.mode === 1
      ? 'Затихание'
      : part.name
const coords = (x, y) => x.toFixed(2) + ',' + y.toFixed(2)
function plot(f) {
  const { anchor, first, last, bar, count, parts, part, phases } = f
  const x = (b) => ((b - first) * 960) / count
  const y = (v) => 152 - 1.34 * v
  const segment = (p) => {
    const a = x(p.start),
      b = x(p.end + 1),
      lo = y(p.from),
      hi = y(p.to),
      k = (b - a) / 3
    return (
      'M' + coords(a, lo) + 'C' + coords(a + k, lo) + ' ' + coords(b - k, hi) + ' ' + coords(b, hi)
    )
  }
  const curves = parts.map(segment).join('')
  const fill = parts
    .map((p) => segment(p) + 'L' + coords(x(p.end + 1), 162) + 'L' + coords(x(p.start), 162) + 'Z')
    .join('')
  const clips = phases
    .map(
      (p) =>
        '<rect data-ends="' +
        p.end +
        '" x="' +
        x(p.start) +
        '" y="0" width="' +
        (x(p.end + 1) - x(p.start)) +
        '" height="164"/>',
    )
    .join('')
  const lines = parts
    .map(
      (p) =>
        '<line class="part-edge" x1="' + x(p.start) + '" y1="7" x2="' + x(p.start) + '" y2="162"/>',
    )
    .join('')
  const ticks = Array.from(
    { length: count + 1 },
    (_, i) => '<path d="M' + x(first + i) + ' 162v' + (i % 4 ? 4 : 8) + '"/>',
  ).join('')
  const current = x(bar + 0.5)
  const scale = parts
    .map(
      (p) =>
        '<span class="' +
        (p.index === part.index ? 'selected' : '') +
        '" data-position="' +
        (((p.start + p.end + 1) / 2 - first) * 100) / count +
        '">' +
        two(p.index + 1) +
        '</span>',
    )
    .join('')
  const stride = count <= 48 ? 8 : count <= 96 ? 16 : count <= 160 ? 24 : 32
  let values = '<em data-position="0">' + first + '</em>'
  for (let b = first + stride; b < last - stride * 0.82; b += stride)
    values += '<em data-position="' + ((b - first) * 100) / count + '">' + b + '</em>'
  values += '<em data-position="100">' + last + '</em>'
  return (
    '<div class="map-ordinals">' +
    scale +
    '</div><svg aria-hidden="true" viewBox="0 0 960 174" preserveAspectRatio="none">' +
    '<defs><linearGradient id="map-ink" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="currentColor" stop-opacity=".37"/><stop offset="1" stop-color="currentColor" stop-opacity=".012"/></linearGradient><clipPath id="bars-read">' +
    clips +
    '</clipPath></defs>' +
    '<rect class="map-selected" x="' +
    x(part.start) +
    '" width="' +
    (x(part.end + 1) - x(part.start)) +
    '" y="0" height="162"/>' +
    '<path class="map-ruler" d="M0 53H960 M0 108H960 M0 162H960"/>' +
    lines +
    '<path class="map-ticks" d="' +
    ticks +
    '"/><path fill="url(#map-ink)" opacity=".23" d="' +
    fill +
    '"/>' +
    '<path class="plan-line" d="' +
    curves +
    '"/><g clip-path="url(#bars-read)"><path fill="url(#map-ink)" d="' +
    fill +
    '"/><path class="played-line" d="' +
    curves +
    '"/></g>' +
    '<line class="map-pointer" x1="' +
    current +
    '" x2="' +
    current +
    '" y1="1" y2="162"/></svg>' +
    (f.current
      ? '<i class="map-dot" data-position="' +
        current / 9.6 +
        '" data-height="' +
        y(f.current.pressure * 100) / 1.74 +
        '"></i>'
      : '') +
    '<div class="map-values">' +
    values +
    '</div>'
  )
}

function sections(f) {
  return f.parts
    .map(
      (p) =>
        '<button data-section="' +
        p.start +
        '" aria-pressed="' +
        (p.index === f.part.index) +
        '">' +
        '<span>' +
        two(p.index + 1) +
        '</span><b>' +
        label(f.anchor, p) +
        '</b><small>' +
        range(p.start, p.end) +
        '</small></button>',
    )
    .join('')
}

// The clock in a trace can swing or change tempo. Measure a hold at the
// start of each actual division. Stop at a fresh attack on the same lane.
function heldThrough(line, row, step, note) {
  const start = line[step - 1]
  if (row === 4 && start.mode < 2 && start.pedal) return 16
  const end = start.elapsed + note.delay + note.seconds
  let until = step
  for (const slot of line.slice(step)) {
    if (slot.elapsed + slot.preroll >= end || slot.notes.some((n) => n.row === row)) break
    until = slot.step + 1
  }
  return until
}

function phrase(label, line, source, selected = [], until = 0) {
  const notes = line.map((n, i) => [n, i]).filter(([n]) => n)
  const where = notes.map(([n, i]) => pitch(n) + ' на шаге ' + (i + 1)).join(', ') || 'пауза'
  const onset = until ? selected[0] + 1 : 0
  const cells = line
    .map((n, i) => {
      const lost = !n && source?.[i]
      const changed = n && (selected.includes(i) || (source && source[i] !== n))
      const held = i >= onset && i < until
      return '<i class="' +
        (lost ? 'missing' : changed ? 'altered' : n ? 'note' : held ? 'held' : '') + '"></i>'
    })
    .join('')
  return (
    '<div class="map-phrase" role="img" aria-label="' +
    label +
    '. ' +
    where +
    (until > onset ? '. На шаге ' + until + ' выделенная нота ещё держится' : '') +
    '"><div><b>' +
    label +
    '</b><span>' +
    (notes.map(([n]) => pitch(n)).join('  ·  ') || 'Пауза') +
    '</span></div><div aria-hidden="true">' +
    cells +
    '</div></div>'
  )
}

function pairedRows(line, entries) {
  let html = ''
  for (const [row, step] of entries) {
    // A carried bass has no attack in this bar. Never draw a new one.
    if (!step) continue
    const tones = line.map((x) => row === 5 ? top(x) : x.notes.find((n) => n.row === row)?.note || 0)
    const note = line[step - 1].notes.find((n) => n.row === row && n.note === tones[step - 1])
    if (!note) continue
    html += phrase(lane(line[0], row), tones, null, [step - 1], heldThrough(line, row, step, note))
  }
  return html
}

function detail(f, view, pinned) {
  const { current: s, source, bar, first, theme, part, line, anchor } = f
  const [title, text] = reading(f)
  const available = barStart(view, bar)
  const mayCompute = !!(view.preview && !pinned && bar <= scoreHorizon && bar > view.head.bar)
  const sub = label(anchor, part) + ' · ' + range(part.start, part.end)
  let html =
    '<div class="map-context">' +
    sub +
    (s ? ' <span>' + chord(s) + '</span>' : '') +
    '</div><h4>' +
    title +
    '</h4><p class="map-why">' +
    text +
    '</p>'
  const moving = line && movingPair(line)
  const sustained = s?.mode < 2 && s.line_pitch && s.held_a
  const ground = line?.findLast((slot) => slot.bass_from)
  if (s?.ground === 2 && !s.overlap && (s.figure || s.bow)) {
    const {slot, row} = landmark(line)
    const firstTouch = line.findIndex(x => x.notes.some(n => n.row === 5)) + 1
    html += pairedRows(line, [[5, firstTouch], [row, slot.step + 1]])
  } else if (s?.ground && !s.overlap && s.edit !== 4 && s.edit !== 1 && s.figure) {
    const figures = line.map((x) => x.notes.find((n) => n.row === 6)?.note || 0)
    if (s.harmony) html += phrase(lane(s, 5) + ' · ' + bar, line.map(top))
    html += phrase(lane(s, 6) + ' · ' + bar, figures)
    const echoes = line.map((x) => x.figure_pitch)
    if (echoes.some(Boolean)) html += phrase('Эхо · 3/16', echoes)
  } else if (ground && source) {
    const bass = line.map((slot) => slot.notes.find((n) => n.row === 4)?.note || 0)
    const links = line.filter((slot) => slot.bass_from)
    html += phrase('Тема · такт ' + source, theme, null, links.map((x) => x.bass_from - 1))
    html += phrase('Бас · такт ' + bar, bass, null, links.map((x) => x.step))
  } else if (s?.reply_target && !s.edit && !s.tie_step && !s.overlap) {
    html += pairedRows(line, [[5, s.reply_from], [6, s.reply_target], [4, s.reply_low_at]])
    html += '<p class="map-hint">Белые клетки отмечают связанные нажатия. Полоска тянется по шагам, на которых нота ещё держится.</p>'
  } else if (moving && !s.edit && !s.held_at) {
    html += pairedRows(line, [[5, moving.line_prior ? 0 : moving.line_at], [6, moving.step + 1]])
    if (moving.line_prior || s.sync_at) html += '<p class="map-hint">' +
      (moving.line_prior && !s.sync_at ? 'Начало ноты осталось в предыдущем такте.' : explain(moving, 6)) + '</p>'
  } else if (sustained && !s.line_prior && (s.mode === 1 || !s.edit)) {
    html += pairedRows(line, [[5, s.line_at]])
  } else if (s && source && line && s.mode !== 1 && (s.edit || s.wait_from)) {
    const now = line.map(top)
    if (source !== bar) html += phrase('Тема · такт ' + source, theme)
    html +=
      '<div class="map-now">' + phrase('Такт ' + bar, now, source === bar ? null : theme) + '</div>'
    if (s.postponed_step && s.edit === 3)
      html += '<p class="map-hint">Окончание из такта ' + (source + 1) + ' · шаг ' +
        s.postponed_step + ' · ' + pitch(s.postponed_pitch) + '</p>'
    if (s.omitted) html += '<p class="map-hint">Пунктир обозначает пропущенную ноту.</p>'
  }
  const join = line?.find((x) => x.join_from)
  if (join) {
    const low = join.notes.find((n) => n.row === 4)
    html += '<p class="map-hint">Клавиши · шаг ' + join.join_from + ' · ' +
      pitch(join.join_pitch) + ' → бас · шаг ' + (join.step + 1) + ' · ' + pitch(low.note) + '</p>'
  }
  if (!s) {
    if (bar < view.head.bar)
      html += '<p class="map-hint">Разбор не записал этот такт. Сохранён только план раздела.</p>'
    else
      html +=
        '<p class="map-hint">Пока известен только план раздела. Состав партий и ноты уточнятся перед вступлением.</p>'
  }
  if (available || mayCompute) {
    const hit = line && landmark(line)
    const caption = available ? 'Разобрать такт ' + bar : 'Рассчитать такт ' + bar
    html += '<button class="map-open" data-visit="' + bar + '">' + caption + htmlArrow + '</button>'
    if (hit)
      html +=
        '<p class="map-hint">' + lane(hit.slot, hit.row) + ' · шаг ' + (hit.slot.step + 1) + '</p>'
  } else if (pinned && view.preview && bar > view.head.bar)
    html += '<p class="map-hint">Снимите фиксацию для расчёта следующих тактов.</p>'
  const links = []
  if (s?.tie_from && barStart(view, bar - 1)) links.push([bar - 1, 'К началу ноты'])
  const jump = (step, row, text, at = bar) =>
    '<button class="map-link" data-visit="' + at + '" data-map-step="' + step +
    '" data-map-row="' + row + '">' + text + (at !== bar ? ' · такт ' + at : '') +
    ' · шаг ' + step + htmlArrow + '</button>'
  if (join) html += jump(join.step + 1, 4, 'Бас под клавишами')
  if (s?.reply_target && !s.overlap) {
    html += jump(s.reply_from, 5, lane(s, 5))
    if (landmark(line).row !== 6) html += jump(s.reply_target, 6, s.mode === 2 ? 'Подголосок' : 'Клавиши под мелодией')
    if (s.reply_low_at && (!join || join.step + 1 !== s.reply_low_at)) html += jump(s.reply_low_at, 4, 'Бас')
  } else if (moving && !s.held_at) {
    if (!moving.line_prior || barStart(view, bar - 1))
      html += jump(moving.line_at, 5, 'Тема', bar - moving.line_prior)
    if (landmark(line).row !== 6) html += jump(moving.step + 1, 6, 'Арпеджио')
  } else if (sustained) {
    if (s.line_prior && barStart(view, bar - 1)) html += jump(s.line_at, 5, 'Начало ноты', bar - 1)
    if (landmark(line).row !== 7) html += jump(1, 7, 'Гармония')
  }
  if (s?.comping)
    html += jump(1 + Math.log2(s.comping), 7, 'Аккорд')
  if (source && source !== bar && barStart(view, source)) links.push([source, 'К теме'])
  if (s?.wait_from && bar !== first + s.wait_from - 1)
    links.push([first + s.wait_from - 1, 'К вопросу'])
  if (s?.omitted && bar + 2 <= part.end) links.push([bar + 2, 'К ответу'])
  if (s?.low_echo)
    html +=
      '<button class="map-link" data-visit="' +
      bar +
      '" data-map-step="' +
      s.low_echo +
      '" data-map-row="4">Ответ баса · шаг ' +
      s.low_echo +
      htmlArrow +
      '</button>'
  for (const [n, t] of links)
    html +=
      '<button class="map-link" data-destination="' +
      n +
      '">' +
      t +
      ' · такт ' +
      n +
      htmlArrow +
      '</button>'
  if (s && title !== label(anchor, part) && !s.edit && !s.overlap && !s.ground)
    html += '<p class="map-note">' + reason(f) + '</p>'
  if (s) {
    const treatment = [
      ['Напряжение', s.pressure],
      ['Яркость', s.shade],
      ['Удаление', s.perspective],
    ]
    const direction =
      [entrance(s), groovePhrase(s)].filter(Boolean).join(' ') ||
      (s.mode === 2
        ? 'Тембр клавиш и открытие хэта следуют за фразой. Бочка и бас остаются в центре стереопанорамы.'
        : s.mode === 3
          ? 'Нажим меняет обертоны внутри аккорда. Удаление меняет соотношение прямого звука и отражений.'
          : 'Положение фразы меняет окраску и долю отражений. У длинных звуков сохраняется фаза.')
    html +=
      '<div class="map-destinations"><h5>Замысел такта</h5>' +
      treatment
        .map(
          ([label, v]) =>
            '<div><span>' +
            label +
            '</span><i><b data-extent="' +
            v * 100 +
            '"></b></i><em>' +
            v.toFixed(2).replace('.', ',') +
            '</em></div>',
        )
        .join('') +
      '<p class="map-hint">' +
      direction +
      '</p></div>'
  }
  return html
}
const place = (root, markup) => {
  const active = root.contains(document.activeElement) ? document.activeElement : null
  const key = active?.getAttributeNames().find((k) => k.startsWith('data-'))
  root.innerHTML = markup
  for (const n of root.querySelectorAll('[data-extent]')) n.style.width = n.dataset.extent + '%'
  for (const n of root.querySelectorAll('[data-position]')) {
    n.style.left = Number(n.dataset.position) + '%'
    if (n.hasAttribute('data-height'))
      n.style.top = 'calc(24px + (100% - 48px) * ' + Number(n.dataset.height) / 100 + ')'
  }
  if (key) {
    const target =
      root.querySelector('[' + key + '="' + active.getAttribute(key) + '"]') ||
      root.querySelector('.map-open') ||
      root.querySelector('[aria-pressed="true"]')
    if (target) target.focus({ preventScroll: true })
  }
}
export function composition(pick, visit) {
  const $ = (id) => document.getElementById(id)
  const chart = $('map-plot')
  // A preview can finish the next bar between pointerdown and click.
  // Keep the same button alive while only the plot or clock advances.
  const markup = new Map()
  function controls(id, html) {
    if (markup.get(id) === html) return
    markup.set(id, html)
    place($(id), html)
  }
  let current,
    previous = ''
  const target = (bar) => {
    if (current) pick(limit(bar, current.first, current.last))
  }
  // Only update the processed fraction of the active bar between
  // decisions. While frozen, this uses the captured clock.
  function clock(view) {
    if (!current) return
    const { head, preview } = view
    const { bar, first, count } = current
    const clip = chart.querySelector('#bars-read rect[data-ends="' + head.bar + '"]')
    if (clip) {
      const end = ((head.bar - first + (head.step + 1) / 16) * 960) / count
      clip.setAttribute('width', Math.max(0, end - Number(clip.getAttribute('x'))))
    }
    if (bar === head.bar && !preview) {
      $('map-state').textContent = 'Такт ' + bar + ' · шаг ' + two(head.step + 1)
    }
    if (!preview) {
      const steps = bar < head.bar ? 16 : bar === head.bar ? head.step + 1 : 0
      $('map-details')
        .querySelectorAll('.map-now i')
        .forEach((cell, i) => cell.classList.toggle('forthcoming', i >= steps))
    }
  }
  const choose = (e) => {
    const b = e.target.closest('button')
    if (!b) return
    if (b.dataset.visit) visit(+b.dataset.visit, +b.dataset.mapStep, +b.dataset.mapRow)
    if (b.dataset.section) {
      if ($('map-disclose').getAttribute('aria-expanded') === 'true') {
        $('map-disclose').setAttribute('aria-expanded', 'false')
        if ($('map-disclose').offsetHeight) $('map-disclose').focus({ preventScroll: true })
      }
      target(+b.dataset.section)
    }
    if (b.dataset.destination) target(+b.dataset.destination)
  }
  $('map-disclose').onclick = () => {
    const toggle = $('map-disclose')
    toggle.setAttribute('aria-expanded', String(toggle.getAttribute('aria-expanded') !== 'true'))
  }
  $('map-parts').onclick = choose
  $('map-details').onclick = choose
  $('map-prev').onclick = () => target(current.bar - 1)
  $('map-next').onclick = () => target(current.bar + 1)
  chart.onclick = (e) => {
    const r = chart.getBoundingClientRect()
    if (r.width && current)
      target(current.first + Math.floor(((e.clientX - r.left) / r.width) * current.count))
  }
  chart.onkeydown = (e) => {
    if (!current) return
    const next = {
      ArrowLeft: current.bar - 1,
      ArrowRight: current.bar + 1,
      ArrowUp: current.bar + 1,
      ArrowDown: current.bar - 1,
      Home: current.first,
      End: current.last,
      PageDown: current.parts[current.part.index + 1]?.start ?? current.last,
      PageUp: current.parts[current.part.index - 1]?.start ?? current.first,
    }[e.key]
    if (next !== undefined) {
      e.preventDefault()
      e.stopPropagation()
      target(next)
    }
    if (e.key === 'Enter') {
      e.preventDefault()
      $('map-details').querySelector('.map-open')?.click()
    }
  }
  return {
    reset() {
      previous = ''
      current = null
      markup.clear()
    },
    get target() {
      return current?.bar
    },
    move(dir) {
      if (current) target(current.bar + dir)
    },
    draw(view, ref, requested, pinned) {
      const anchor = barStart(view, ref.bar)
      const to = barStart(view, requested ?? ref.bar)
      const key = [
        anchor.seed,
        ref.mode,
        ref.bar,
        view.head.bar,
        requested,
        pinned,
        view.preview,
        anchor.edit,
        anchor.movement.map((x) => x.role + '.' + x.end),
        to?.actual,
        to?.edit,
        to?.chord,
        to?.path_draw,
      ].join('/')
      if (key === previous) return clock(view)
      const f = outline(view, ref, requested)
      if (!f) return
      current = f
      previous = key
      const { first, last, bar, part } = f
      $('map-disclose').firstElementChild.textContent =
        two(part.index + 1) + '  ' + label(anchor, part) + ' · ' + range(part.start, part.end)
      $('map-title').textContent =
        ref.mode === 2
          ? 'Трек ' +
            (anchor.record_id - Number(anchor.overlap > 0 && anchor.overlap > anchor.harmony_at))
          : 'Музыкальный цикл'
      $('map-span').textContent =
        'Такты ' + range(first, last) + ' · ' + Math.round(ref.bpm) + ' уд/мин'
      $('map-history').textContent = view.preview ? 'Рассчитано' : 'Исполнено'
      $('map-state').textContent =
        'Такт ' +
        bar +
        ' · ' +
        (f.current?.actual
          ? view.preview
            ? 'расчёт'
            : 'исполнен'
          : f.current
            ? 'прогноз'
            : 'план')
      if (
        (bar === first && document.activeElement === $('map-prev')) ||
        (bar === last && document.activeElement === $('map-next'))
      )
        chart.focus({ preventScroll: true })
      $('map-prev').disabled = bar === first
      $('map-next').disabled = bar === last
      chart.setAttribute('aria-valuemin', first)
      chart.setAttribute('aria-valuemax', last)
      chart.setAttribute('aria-valuenow', bar)
      chart.setAttribute('aria-valuetext', 'Такт ' + bar + ', ' + label(anchor, part))
      place(chart, plot(f))
      controls('map-parts', sections(f))
      controls('map-details', detail(f, view, pinned))
      clock(view)
    },
  }
}
