import { landscapes } from './profile.js'
// Only engine data and built-in labels enter the report markup. User
// titles are displayed exclusively as text by the host.
import {
  lane,
  section,
  pitch,
  duration,
  syllable,
  styles,
  groovePhrase,
  grounds,
  groundPhrase,
  entrance,
  gesture,
  chord,
  chordTones,
  changes,
  names,
  buses,
  hit,
  origin,
  explain,
  lineSource,
  masks,
  rhythmReason,
  figureReason,
  holding,
  rangeOf,
  tone,
  actions,
  places,
} from './decisions.js'
import { atIndex, indexOf, nextAttack } from './trace.js'
const decimal = (n, k = 2) => (+n.toFixed(k)).toString().replace('.', ',')
const hz = (n) => (n >= 1000 ? decimal(n / 1000, 1) + ' кГц' : Math.round(n) + ' Гц')
const ms = (n) => decimal(n * 1000, 1) + ' мс'
function relative(dt) {
  return Math.abs(dt) < 0.00005
    ? 'по сетке'
    : (dt < 0 ? 'раньше на ' : 'позже на ') + ms(Math.abs(dt))
}
const pan = (n) =>
  Math.abs(n) < 0.005
    ? 'центр'
    : decimal(Math.abs(n) * 100, 0) + (n < 0 ? '% влево' : '% вправо')
const arrow = '<svg aria-hidden="true"><use href="#arrow-next"/></svg>'
function pairs(entries) {
  return (
    '<dl class="report-pairs">' +
    entries
      .map(([name, value]) => '<div><dt>' + name + '</dt><dd>' + value + '</dd></div>')
      .join('') +
    '</dl>'
  )
}
function details(id, title, content) {
  return (
    '<details data-open="' +
    id +
    '"><summary>' +
    title +
    arrow +
    '</summary>' +
    content +
    '</details>'
  )
}
function strip(name, mask, step) {
  const where = [],
    marks = []
  for (let i = 0; i < 16; i++) {
    const set = hit(mask, i)
    if (set) where.push(i + 1)
    marks.push('<i class="' + (set ? 'on ' : '') + (i === step ? 'chosen' : '') + '"></i>')
  }
  const label = name + ' — ' + (where.join(', ') || 'пауза')
  return (
    '<div class="mask" role="img" title="' +
    label +
    '" aria-label="' +
    label +
    '"><span>' +
    name +
    '</span>' +
    marks.join('') +
    '</div>'
  )
}
function comparison(label, rows) {
  const list = rows.filter(Boolean)
  const range =
    Math.max(1, ...list.map(([, v]) => v)) - Math.min(-1, ...list.map(([, v]) => v))
  const zero = Math.min(-1, ...list.map(([, v]) => v))
  return (
    '<div class="ranked"><div><h5>' +
    label +
    '</h5><span>Меньше — лучше</span></div>' +
    list
      .map(
        ([n, v], i) =>
          '<div class="rank-line' +
          (i === 0 ? ' winner' : '') +
          '"><span>' +
          n +
          '</span><i><b data-width="' +
          Math.max(2, (100 * (v - zero)) / range) +
          '"></b></i><strong>' +
          v +
          '</strong></div>',
      )
      .join('') +
    '</div>'
  )
}
const rules = [
  '',
  'Не дальше девяти полутонов от предыдущей ноты. Отклонение от цели × 5, плюс длина хода. Каждый полутон сверх квинты добавляет 16. Повтор последней ноты добавляет 25, возврат через одну — 5. За совпадение со звучащим голосом аккорда добавляется 8, за сближение с ближайшим вступлением темы до полутона — 30. Под долгой нотой остаются терции, кварты, квинты и сексты с переносом на октаву.',
  'Оценивается расстояние до цели в полутонах. Соседние полутоны вокруг зарезервированных голосов исключены.',
  '',
  '',
  'Отклонение от цели × 4, плюс расстояние от предыдущего тона. Шаг ограничен пятью полутонами.',
  'Отклонение от цели × 3. Повтор предыдущей ноты добавляет 8, если сама тема его не требует.',
  'Отклонение от цели × 5 плюс длина хода. Каждый полутон сверх шести добавляет 18. Третья одинаковая нота подряд добавляет 26.',
]
rules[19] = 'На этом шаге у повторяющегося рисунка одна высота. Секвенсор проверяет аккорд и занятые ноты. Если сыграть её нельзя, остаётся пауза.'
rules[20] = 'Нота берётся из рисунка, переносится на октаву и растягивается. Новая мелодия в паузах не подбирается.'
rules[17] = 'Расстояние от цели умножается на пять. Добавляется длина хода и ещё семь за каждый полутон сверх пяти. Повтор последней ноты стоит 19.'
rules[18] = 'Расстояние от цели умножается на пять. На опорной ноте стоимость движения не учитывается. Первой выбирается ближайшая свободная высота.'
rules[15] =
  'Подголосок идёт под мелодией на расстоянии от терции до сексты, без тритона. Каждый полутон движения стоит 1, сверх пяти — ещё 4. Интервал с мелодией шире терции добавляет 5, звук вне основного трезвучия — 6, совпадение с басом через октаву — 3.'
rules[16] =
  'Расстояние до ноты темы умножается на её вес, отклонение от цели и ход от предыдущей ноты — на 2. Каждый полутон хода сверх четырёх стоит ещё 7. Расстояние с басом в один полутон или тритон добавляет 24, в два полутона — 5. Интервалы с басом считаются в пределах октавы.'
function selection(r, i, s) {
  const table = comparison(
    'Из ' + r.count + ' ' + (r.count === 1 ? 'варианта' : 'вариантов'),
    [
      [pitch(r.pitch), r.price],
      r.other && [pitch(r.other), r.cost],
      r.third && [pitch(r.third), r.cost3],
    ],
  )
  const extra = []
  if (r.blocks)
    extra.push(
      'Исключено при проверке партий — ' +
        r.blocks +
        '. Лучший из исключённых вариантов — ' +
        pitch(r.excluded) +
        ' (' +
        r.block_cost +
        ').',
    )
  if (r.other && r.price === r.cost)
    extra.push(
      'При равном результате остаётся первый вариант в порядке перебора от нижней ноты.',
    )
  const params = [
    [r.kind === 15 ? 'Терция вниз' : 'Цель', pitch(r.goal)],
    ['Диапазон', pitch(r.low) + '–' + pitch(r.high)],
  ]
  if (r.previous)
    params.push([
      r.kind === 9
        ? 'В теме'
        : r.kind === 3
          ? 'Опора'
          : r.kind === 4
            ? 'Верхний голос'
            : 'Предыдущая',
      pitch(r.previous),
    ])
  if (r.kind === 15) {
    params.push([lane(s, 5) + ' · шаг ' + s.reply_from, pitch(s.reply_key)])
    if (s.reply_low) params.push([
      s.reply_low_at ? 'Бас · шаг ' + s.reply_low_at : 'Длящийся бас', pitch(s.reply_low),
    ])
    params.push(['Полутонов ниже', r.original - r.pitch])
  }
  if (r.kind === 1) {
    params.push(['До учёта темы', pitch(r.original)])
    if (s.line_pitch) params.push(['Последняя нота темы', lineSource(s)])
    if (s.line_motion) params.push(['Ход темы в полутонах', (s.line_motion > 0 ? '+' : '') + s.line_motion])
    if (s.line_seconds) params.push(['До снятия в момент входа', ms(s.line_seconds)])
    if (r.landing) params.push(['Дальше у темы', pitch(r.landing)])
  }
  if (r.kind === 16) {
    params.push(['В исходной фразе', pitch(r.original)], ['Вес ноты темы', r.weight])
    if (r.landing) params.push(['Басовая опора', pitch(r.landing)])
  }
  if (r.kind === 11 || r.kind === 12) {
    params.push(
      ['В исходной фразе', pitch(r.original)],
      ['Ход в полутонах', (r.interval > 0 ? '+' : '') + r.interval],
      ...(r.landing ? [['Опора на выходе', pitch(r.landing)]] : []),
      ['Оценка продолжения', r.remaining],
    )
  }
  if (r.kind === 13 || r.kind === 14 || (r.kind === 8 && r.landing)) {
    if (r.borrowed || (s.mode === 0 && s.edit === 4 && r.original))
      params.push(['В исходной фразе', pitch(r.original)])
    if (r.kind === 14)
      params.push(['Ход в полутонах', (r.interval > 0 ? '+' : '') + r.interval])
    if (r.landing) params.push(['Опора на выходе', pitch(r.landing)])
    if (r.hold)
      params.push([
        'Общие ноты',
        Array.from({ length: 12 }, (_, i) => i)
          .filter((i) => (r.hold & (1 << i)) !== 0)
          .map(tone)
          .join(' · '),
      ])
    params.push(['Оценка продолжения', r.remaining])
  }
  if (r.prior) params.push(['Через одну', pitch(r.prior)])
  const linked = r.repeat && (r.kind === 7 || r.kind === 8)
    ? ' При близких вступлениях повтор добавляет ещё ' + r.repeat +
      ', каждый полутон сверх четырёх добавляет ещё ' + r.weight + '.'
    : ''
  const path =
    ' Учитывается лучший путь до конца фразы.' +
    (r.landing ? ' Каждый полутон сверх шести до опоры на выходе добавляет 17.' : '') +
    (r.hold ? ' Если длинную ноту придётся прервать при смене аккорда, добавляется 36.' : '')
  const rule =
    r.kind === 13
      ? 'Расстояние до цели × 5 плюс длина хода. Каждый полутон сверх квинты добавляет 18. За повтор при смене цели добавляется 17.' +
        path
      : r.kind === 14
        ? 'Расстояние до цели × 3 и отклонение от заданного хода × 4. В рисунке ход ограничен квинтой. Замена движения повтором добавляет 30, замена повтора движением — 14, смена направления — 24. Каждый полутон сверх квинты добавляет 28.' +
          path
        : r.kind === 3 || r.kind === 4
          ? 'Расстояние до цели × ' +
            r.weight +
            ' плюс длина хода от опоры. Каждый полутон сверх пяти добавляет 4.' +
            (r.repeat
              ? ' За повтор опоры прибавляется ' + r.repeat + '.'
              : ' Повтор опоры допустим без надбавки.') +
            (s.intent === 8 ? ' В конце фразы секунда над основным тоном добавляет 8.' : '')
          : r.kind === 7
            ? rules[7] +
              ' За повтор при смене цели добавляется ' +
              (s.mode === 0 ? 14 : 5) +
              '.' + linked
            : r.kind === 8
              ? rules[7] +
                linked +
                ' Повтор при смене цели добавляет 5. В конце фразы добавляется 19 за ноты вне основного и направляющего тонов.' +
                (r.landing
                  ? ' Повтор опоры на выходе добавляет 15. Каждый полутон сверх шести до неё добавляет 34.'
                  : '')
              : r.kind === 10
                ? 'Берутся только звуки аккорда между опорами. Больший из двух ходов умножается на три. Прибавляется расстояние до второй опоры. Оба хода должны быть не шире тона.'
                : r.kind === 9
                  ? s.mode === 2
                    ? 'Расстояние до цели × 4, плюс расстояние от ноты в запомненной теме. Варианты вне текущего аккорда исключены.'
                    : 'Расстояние до запомненной ноты × 5. Рассматриваются только звуки текущего аккорда.'
                  : r.kind === 11 || r.kind === 12
                    ? 'Расстояние до цели × 3, отклонение от заданного хода × 4. За замену движения повтором или наоборот прибавляется 14, за смену направления 24. Каждый полутон сверх квинты стоит 28. К оценке добавляется лучший путь до конца ответа.' +
                      (r.landing ? ' За каждый полутон сверх шести до предполагаемой опоры на выходе прибавляется 34.' : '')
                    : rules[r.kind]
  return (
    table +
    (extra.length ? '<p class="minor">' + extra.join(' ') + '</p>' : '') +
    details('pitch' + i, 'Как получены оценки', pairs(params) + '<p>' + rule + '</p>')
  )
}
function inversion(s) {
  const v = s.voicing
  if (!v.count) return ''
  const line = (values) => values.filter(Boolean).map(pitch).join(' ') || 'Вступление'
  const rows = [
    [line([v.low, v.mid, v.high]), v.cost],
    v.count > 1 && [line([v.low2, v.mid2, v.high2]), v.cost2],
  ]
  const rule =
    s.mode === 2 && s.ground === 2 && s.bow
      ? 'Струна продлевает опорную ноту рисунка на октаву выше. В паре тактов нет другого долгого голоса.'
      : s.mode === 2 && v.top && s.ground !== 3
      ? 'Мелодия остаётся на ' + pitch(v.top) + '. Дополнительные голоса выбираются с учётом баса, занятых высот и расстояния до предыдущего аккорда.'
      : s.mode === 2 && s.ground === 3
      ? 'Верхняя нота уже выбрана. Внизу предпочтительны терция и септима без удвоения мелодии. Каждый полутон движения от прошлого аккорда стоит 2 балла, после пяти полутонов добавляются ещё 2. Учитывается расстояние между соседними клавишами.'
      : s.mode === 2
      ? 'Три голоса двигаются от прежней позиции. Каждый полутон движения стоит 3 балла, сверх пяти — ещё 3. Учитываются верхняя нота, ширина созвучия и нижний интервал.'
      : s.mode === 3
        ? 'Общие ноты уменьшают оценку. Учитываются мелодия двух тактов, переходящие ноты и расстояние до верхней границы ' +
          pitch(v.top) + '.'
        : 'Вместе оцениваются три струны. Общие ноты сохраняют длительное звучание. Чем дольше мелодия занимает близкую высоту, тем дороже совпадение.'
  return (
    comparison('Голоса вместе', rows) +
    details(
      'chord',
      'Выбор обращения',
      pairs([
        ['До смены', line([v.prev_low, v.prev_mid, v.prev_high])],
        ['Сочетаний', v.count],
        ...(s.mode === 3 && v.protected
          ? [['У темы в двух тактах', line(Array.from({ length: 22 }, (_, i) =>
              hit(v.protected, i) ? i + 57 : 0))]]
          : []),
        ...(s.mode < 2 && s.line_pitch
          ? [['Самая долгая нота', lineSource(s)], ['В этом такте', ms(s.line_seconds)]]
          : []),
      ]) +
        '<p>' +
        rule +
        '</p>',
    )
  )
}
function ensemble(s, row) {
  const groups = Array.from(new Set(s.notes.map((n) => n.row))).filter((i) => i !== row)
  if (!groups.length) return ''
  return (
    '<div class="joint"><h5>На этом же шаге</h5>' +
    groups
      .map((i) => {
        const n = s.notes.filter((n) => n.row === i)
        return (
          '<button data-party="' +
          i +
          '">' +
          lane(s, i) +
          '<span>' +
          (n[0].note ? n.map((t) => pitch(t.note)).join(' ') : names[n[0].instrument]) +
          '</span>' +
          arrow +
          '</button>'
        )
      })
      .join('') +
    '</div>'
  )
}
function branch(s) {
  if (!s.path_action) return ''
  const weights = [s.path_theme, s.path_answer, s.path_lift, s.path_space, s.path_return]
  const total = weights.reduce((n, w) => n + w, 0)
  const summary = 'Ветка фразы · ' + actions[s.path_action]
  const path = [s.path_older, s.path_last].filter(Boolean).map((i) => actions[i])
  const context = path.length ? '<span>До этого</span> ' + path.join(' → ') : ''
  let html =
    '<div class="path-flow">' +
    (context ? '<p>' + context + '</p>' : '') +
    '<p>' +
    places[s.path_place] +
    ' → <strong>' +
    actions[s.path_action] +
    '</strong></p></div>'
  if (!s.path_draw) {
    const cause = {
      1: 'Первая фраза закрепляет тему. У следующих фраз появится материал для ответа.',
      4: s.overlap
        ? 'Входящий трек возвращает опорный рисунок после передачи клавиш.'
        : s.mode === 3
          ? 'В репризе точно повторяется первый вопрос солиста. Окончание может измениться.'
          : 'Здесь партитура возвращается к теме.',
      6: 'Сейчас клавиши переходят от одного трека к другому. Обе партии освобождают место для смены рисунка.',
    }
    return details(
      'path',
      summary,
      html + '<p>' + cause[s.path_place] + ' На этой границе выбор закреплён.</p>',
    )
  }
  const selected = actions[s.path_action]
  let edge = 0
  const chart = weights
    .map((weight, i) => {
      const picked = s.path_action === i + 1
      const start = edge + 1
      edge += weight
      let comment
      if (weight) comment = weight === 1 ? String(edge) : start + '–' + edge
      else if (hit(s.path_blocked, i)) comment = 'Повтор'
      else if (s.path_place === 5 && (i === 0 || i === 2)) comment = 'Конец фразы'
      else if (s.path_place === 7 && (i === 2 || i === 3)) comment = 'Сведение'
      else if (s.path_still && i === 2) comment = 'Сон'
      else if (s.path_late && i === 1) comment = 'Поздний сон'
      else comment = 'Вне формы'
      return (
        '<div class="path-row"' +
        (picked ? ' aria-current="step"' : '') +
        '><span>' +
        actions[i + 1] +
        '</span><i aria-hidden="true"><b data-left="' +
        (100 * (start - 1)) / total +
        '" data-width="' +
        (100 * weight) / total +
        '"></b>' +
        (picked ? '<em data-left="' + (100 * (s.path_draw - 0.5)) / total + '"></em>' : '') +
        '</i><span>' +
        comment +
        '</span></div>'
      )
    })
    .join('')
  html +=
    '<p>Движок выбрал число <b>' +
    s.path_draw +
    ' из ' +
    total +
    '</b>. Оно попало на ветку «' +
    selected +
    '». Чем больше вес, тем шире полоса.</p><div class="path-chart">' +
    chart +
    '</div>'
  const reason = {
    2: 'На этапе развития энергия влияет на подъём и паузы. Вариативность сдвигает вес от темы к ответу и подъёму.',
    3: 'Контраст усиливает разницу между подъёмом и разрежением. Чем больше вариативность, тем вероятнее ответ.',
    5: 'В окончании фразы тема и подъём исключены.',
    7: 'До передачи клавиш оба трека удерживают общий ритм. Подъём и разрежение исключены.',
  }
  const why = []
  if (s.path_still) {
    if (s.path_place === 5) why.push('В окончании фразы тема исключена.')
    why.push(
      s.path_late
        ? 'В поздней части сна исключены подъём и ответ. У разрежения выше вес.'
        : 'Во сне подъём исключён, у разрежения выше вес.',
    )
  } else why.push(reason[s.path_place])
  if (s.path_before) {
    const old = actions[s.path_last]
    if (s.path_blocked)
      why.push(
        'Ветка «' +
          old +
          '» исключена ' +
          (s.path_older === s.path_last
            ? 'после двух повторов подряд.'
            : 'сразу после её исполнения.'),
      )
    else
      why.push(
        'У предыдущей ветки «' +
          old +
          '» вес уменьшен с ' +
          s.path_before +
          ' до ' +
          weights[s.path_last - 1] +
          '.',
      )
  }
  if (!s.path_still && s.path_place !== 5)
    why.push(
      (s.path_place === 7 ? '' : 'Энергия ' + s.path_energy + ' из 8. ') +
        'Вариативность ' +
        s.path_variety +
        ' из 8.',
    )
  if (weights.filter(Boolean).length === 1)
    why.push('Осталась одна ветка «' + selected + '».')
  html += '<p class="minor">' + why.join(' ') + '</p>'
  return details('path', summary, html)
}
// The thin vertical line marks the beat under the sustained note.
// The horizontal bar is scored time. Milliseconds are the actual gate
// command, excluding sample decay, effects and delay before the onset.
function timing(view, s, row, notes) {
  const groups = []
  for (const n of notes) {
    if (!n.units) continue
    const group = groups.find(([first]) => first.from === n.from && first.units === n.units)
    if (group) group.push(n)
    else groups.push([n])
  }
  return groups.map((group) => noteSpan(view, s, row, group, groups.length > 1)).join('')
}
function noteSpan(view, s, row, group, split) {
  const first = group[0]
  const from = first.from == null ? s : atIndex(view, first.from)
  const held = first.from != null
  const times = group.map((n) => Math.round(n.seconds * 1000))
  const lo = Math.min(...times),
    hi = Math.max(...times)
  const gates = lo === hi ? lo : lo + '–' + hi
  const start = 2 * from.step
  const quarters = Math.max(4, Math.ceil((start + first.units) / 8))
  const full = quarters * 8
  const title = [
    '',
    'Короткая нота',
    'Связная фраза',
    'Окончание',
    'Синкопа',
    'После акцента',
    'Затакт',
    'Приглушённое касание',
    'Флажолет',
  ][first.art]
  const beat = first.across
  const ticks = Array.from(
    { length: quarters },
    (_, i) => '<span' + (i === 4 ? ' class="barline"' : '') + '>' + ((i % 4) + 1) + '</span>',
  ).join('')
  const label =
    'Шаг ' +
    (from.step + 1) +
    ', длительность ' +
    duration(first.units) +
    ', удержание ' +
    gates +
    ' мс'
  let html =
    '<div class="note-time"><div class="note-heading"><b>' +
    (split ? group.map((n) => pitch(n.note)).join(' · ') : title) +
    '</b><span>' +
    duration(first.units) +
    '<i> · </i>удержание ' +
    gates +
    ' мс</span></div>' +
    '<div class="note-rule" role="img" aria-label="' +
    label +
    '" title="' +
    label +
    '">' +
    ticks +
    '<b data-left="' +
    (100 * start) / full +
    '" data-width="' +
    (100 * first.units) / full +
    '"></b>' +
    (beat ? '<i data-left="' + (100 * 2 * (beat - 1)) / full + '"></i>' : '') +
    '</div>'
  if (beat) {
    const lead = duration(2 * (beat - from.step - 1))
    const until =
      beat === 17
        ? 'такта ' + (from.bar + 1)
        : ['', '', 'второй доли', 'третьей доли', 'четвёртой доли'][1 + (beat - 1) / 4]
    const entry = from.sync_shift
      ? 'Вступление перенесено с шага ' + beat + ' на шаг ' + (from.step + 1) + '. '
      : 'Акцент на шаге ' + (from.step + 1) + ' звучит за ' + lead + ' до ' + until + '. '
    const reason =
      beat === 17
        ? 'Общая нота двух тактов позволяет басу продолжить без нового удара.'
        : from.mode === 2 && hit(from.drums, beat - 1)
          ? 'Бочка отмечает долю на шаге ' +
            beat +
            ', ' +
            (row === 4 ? 'бас держит ноту.' : 'клавиши продолжают звучать.')
          : 'На шаге ' + beat + ' мелодия продолжается без новой атаки.'
    html += '<p class="minor">' + entry + reason + '</p>'
    const to = held ? from : atIndex(view, indexOf(from) - from.step + beat - 1)
    if (to)
      html +=
        '<button class="note-jump leap" data-jump="' +
        indexOf(to) +
        '" data-row="' +
        row +
        '">' +
        (held ? 'К началу' : 'К доле') +
        (to.bar !== s.bar ? ' · такт ' + to.bar : '') +
        ' · шаг ' +
        (to.step + 1) +
        arrow +
        '</button>'
  }
  return html + '</div>'
}

function choice(view, s, row) {
  const played = s.notes.filter((n) => n.row === row)
  const hold = played.length ? [] : holding(view, s, row)
  const ranks = s.choices.filter((r) => r.row === row)
  const sounding = played.length ? played : hold
  const next = nextAttack(view, s, 1, row)
  const title = sounding.length
    ? sounding[0].note
      ? sounding.map((n) => pitch(n.note)).join(' · ')
      : names[sounding[0].instrument]
    : row === 6 && s.figure_return ? 'Эхо · ' + pitch(s.figure_pitch) : 'Пауза'
  const instrument = sounding[0]?.note ? names[sounding[0].instrument] : ''
  const info = hold.length ? 'Продолжение по партитуре' : origin(view, s, row)
  let html =
    '<h4>' +
    title +
    (sounding.length === 1 && sounding[0].note
      ? ' <small>' + syllable(sounding[0].note) + '</small>'
      : '') +
    '</h4><div class="subtitle">' +
    [lane(s, row), instrument, info].filter(Boolean).join(' · ') +
    '</div>'
  const start = hold.length && hold[0].from != null ? atIndex(view, hold[0].from) : null
  const why = start
    ? 'Начало ' +
      (start.bar === s.bar ? '' : 'в такте ' + start.bar + ' ') +
      'на шаге ' +
      (start.step + 1) +
      '. Здесь звук ещё держится.'
    : explain(s, row)
  html += '<p class="why">' + why + '</p>'
  if (row === 6 && s.figure_return) {
    const echo = atIndex(view, indexOf(s) - 3)
    if (echo?.notes.some((n) => n.row === 6 && n.note === s.figure_pitch))
      html += '<button class="note-jump leap" data-jump="' + indexOf(echo) +
        '" data-row="6">К щипку ' + pitch(s.figure_pitch) + ' · такт ' + echo.bar +
        ' · шаг ' + s.figure_origin + arrow + '</button>'
  }
  if (row === 6 && s.reply_target && played.length) {
    const source = view.bars.get(s.bar)?.[s.reply_from - 1]
    const key = source?.notes.find((n) => n.row === 5 && n.note === s.reply_key)
    if (key) {
      const before = Math.round(1000 * (source.elapsed + key.delay + key.seconds -
        (s.elapsed + played[0].delay + played[0].seconds)))
      const subject = s.mode === 2 ? 'подголосок' : 'аккомпанемент'
      const when = before === 0 ? 'вместе с мелодией' :
        'на ' + Math.abs(before) + ' мс ' + (before > 0 ? 'раньше ' : 'позже ') +
        (s.mode === 2 ? 'клавиш' : 'мелодии')
      html += '<p class="minor">По партитуре ' + subject + ' отпускает ноту ' + when + '.</p>'
    }
  }
  if ((row === 6 && (s.mode === 3 || s.reply_target)) || (row === 7 && s.mode < 2 && s.held_a)) {
    const inside = row === 6 && s.reply_target
    const at = inside ? s.reply_from : s.line_at
    const note = inside ? s.reply_key : s.line_pitch
    const source = at && view.bars.get(s.bar - (inside ? 0 : s.line_prior))?.[at - 1]
    if (source && source.notes.some((n) => n.row === 5 && n.note === note))
      html += '<button class="note-jump leap" data-jump="' + indexOf(source) +
        '" data-row="5">К ноте ' + pitch(note) +
        (source.bar !== s.bar ? ' · такт ' + source.bar : '') +
        ' · шаг ' + at + arrow + '</button>'
  }
  html += timing(view, s, row, sounding)
  if (s.wind_from && row === 6 && played.length) {
    html += '<p class="minor">Легато · ' + pitch(s.wind_from) + ' → ' + pitch(played[0].note) +
      '. Новая высота подхватывает дыхание без повторной атаки языком.</p>'
  }
  if (s.legato_from && row === 5 && played.length) {
    const lead = Math.max(...played.map((n) => n.note))
    const slide = s.layers.some((v) => v.row === 5 && v.note === lead && v.model)
    html +=
      '<p class="minor">Легато · ' +
      pitch(s.legato_from) +
      ' → ' +
      pitch(lead) +
      (slide
        ? '. Синтезатор соединяет высоты коротким скольжением.'
        : '. Атака смягчена, предыдущая нота ещё затихает.') +
      '</p>'
  }
  if (s.mode === 2 && row === 0 && played.length)
    html +=
      '<p class="minor">После атаки корпус бочки резонирует на ' +
      pitch(s.kick_note) +
      '. Тоника или квинта выбрана на весь трек. Смена аккорда эту настройку сохраняет.</p>'
  if (s.mode < 2 && row === 7 && played.length && !s.line_pitch) {
    const kept = holding(view, s, row)
    if (kept.length)
      html +=
        '<p class="minor">Без новой атаки продолжаются ' +
        kept.map((n) => pitch(n.note)).join(' · ') +
        '.</p>'
  }
  if (
    played.length &&
    s.mode === 2 &&
    (row === 4 || row === 5) &&
    !s.response &&
    !(s.sync_shift && s.sync_at === s.step + 1 && s.sync_row === row)
  ) {
    const reason = rhythmReason(s, row)
    if (reason) html += '<p class="minor">' + reason + '</p>'
  }
  if (ranks.length) {
    html += selection(ranks[0], 0, s)
    if (ranks[1])
      html += details(
        'second',
        'Второй голос · ' + pitch(ranks[1].pitch),
        selection(ranks[1], 1, s),
      )
  }
  if (
    (row === 7 && s.mode < 2 && s.held_c) ||
    (s.mode === 2 && row === 7 && played.length && s.bow) ||
    (row === 5 && s.ground === 3 && played.length) ||
    (played.length &&
      ((row === 5 && s.mode === 2 && !s.ground && (ranks.length === 0 || s.voicing.top > 0) && s.response !== s.step + 1) || (row === 7 && s.mode === 3)))
  )
    html += inversion(s)
  if (row >= 4) {
    const grip = s.mode === 2 && hit(s.comping, s.step)
    if (grip) {
      // Use actual key presses. The scale mask can also contain
      // extensions that were left out of this particular voicing.
      const keys = s.notes.filter(n => n.row >= 4).map(n => n.note).sort((a, b) => a - b)
      const mask = keys.reduce((bits, key) => bits | (1 << (key % 12)), 0)
      html += '<div class="chord-row"><span>Вместе</span><b>' +
        chord({ root: s.root, chord: mask }) + '</b><span>' + keys.map(pitch).join(' ') + '</span></div>'
    }
    html +=
      '<div class="chord-row"><span>' + (grip ? 'План' : 'Гармония') + '</span><b>' +
      chord(s) +
      '</b><span>' +
      chordTones(s).map(tone).join(' ') +
      '</span></div>'
  }
  if (!played.length && next) {
    html +=
      '<button class="leap" data-jump="' +
      indexOf(next) +
      '" data-row="' +
      row +
      '">Следующее вступление · ' +
      (next.bar !== s.bar ? 'такт ' + next.bar + ', ' : '') +
      'шаг ' +
      (next.step + 1) +
      arrow +
      '</button>'
  }
  const seq = masks(s, row)
  if (seq.length > 1) {
    const steps = seq.map(([n, m]) => strip(n, m, s.step)).join('')
    if (seq.every(([, mask]) => mask === seq[0][1]) && seq.length === 5) {
      html +=
        '<div class="route-grid"><h5>Ритм мотива</h5>' +
        strip('Шаги', seq[0][1], s.step) +
        '<p class="minor">Исходный рисунок прошёл все этапы без изменений.</p></div>' +
        details('allMasks', 'Этапы обработки ритма', steps)
    } else html += '<div class="route-grid"><h5>Откуда взялся ритм</h5>' + steps + '</div>'
    if (row === 6 && played.length) html += '<p class="minor">' + figureReason(s) + '</p>'
  }
  if (s.mode === 2 && s.overlap && row >= 4)
    html +=
      '<p class="minor">Источник партии — ' +
      styles[row === 5 || row === 7 ? s.deck_high : row === 6 ? s.deck_figure : s.deck_low] +
      '.</p>'
  html += branch(s)
  html += ensemble(s, row)
  if (!s.actual)
    html +=
      '<p class="forecast-note">' +
      (origin(view, s, row) === 'В плане'
        ? 'Сетка уже записана. Исполнение уточняется на шаге.'
        : 'Расчёт на копии состояния. Смена режима или настроек может изменить решение.') +
      '</p>'
  return html
}
function progression(view, s) {
  const route = view.bars.get(s.bar)[0].road
  if (!route?.length) return ''
  const unit = route[0].span
  const current = Math.floor(s.phrase / unit)
  const reason =
    s.mode === 2
      ? 'В этой фразе трека один аккорд приходится на два такта. На стыке треков действует отдельная гармония.'
      : s.mode === 3
        ? 'Гармония меняется по двухтактовому плану текущей части. Тема и арпеджио выбирают ноты из одного созвучия.'
        : 'Партитура выбрала последовательность на восемь тактов. Мелодия и сопровождение опираются на неё вместе.'
  const lines = route
    .map((c, i) => {
      const first = i * unit + 1
      return (
        '<div' +
        (current === i ? ' aria-current="step"' : '') +
        '><span>' +
        (unit === 1 ? first : first + '–' + (first + 1)) +
        '</span><b>' +
        chord(c) +
        '</b></div>'
      )
    })
    .join('')
  return (
    '<div class="harmonic-route"><h5>Аккорды фразы</h5><div>' +
    lines +
    '</div><p class="minor">' +
    reason +
    '</p></div>'
  )
}
function form(view, s) {
  let html = '<h4>' + section(s) + '</h4>'
  const total = rangeOf(s)
  html +=
    '<div class="subtitle">' +
    (s.overlap ? 'Клавиши · такт ' : 'Такт ') +
    (s.phrase + 1) +
    ' из ' +
    total +
    ' · ' +
    chord(s) +
    '</div>'
  html +=
    '<div class="phrase-strip" aria-hidden="true">' +
    Array.from(
      { length: total },
      (_, i) =>
        '<i class="' + (i === s.phrase ? 'here' : i < s.phrase ? 'past' : '') + '"></i>',
    ).join('') +
    '</div>'
  const entry = entrance(s)
  if (entry) html += '<p class="why">' + entry + '</p>'
  if (s.ground && !s.overlap) {
    const home = s.bar - s.movement_at
    html += '<p class="why">' + groundPhrase(s) + '</p>' + pairs([
      ['Движение', grounds[s.ground]],
      ['Рисунок', String(s.variation_at + 1)],
      ...(s.solo_patch ? [['Ведёт фразу', names[s.solo_patch]]] : []),
      ...(s.figure_home ? [[lane(s, 6), 'с такта ' + (home + s.figure_home - 1)]] : []),
      ...(s.home_bar ? [['Первая фраза', 'такт ' + (home + s.home_bar - 1)]] : []),
      ...(s.figure_delay ? [['Эхо', '3/16 · ' + ms(45 / s.bpm)]] : []),
    ])
  } else if (s.subject && !s.ground) {
    const writing = [
      'Рифф. Возвращаются первые ноты. В середине меняется окончание.',
      'Дуга. Мелодия поднимается к вершине и спускается к опоре.',
      'Выдержанный тон. Вокруг опорной ноты меняются бас и аккорды.',
      'Вопрос и ответ. Начало повторяется, окончание меняет направление.',
    ]
    const position = [
      'Начало темы',
      'Отклик',
      'Повтор',
      'Поворот',
      'Развитие',
      'Продолжение',
      'Подход к опоре',
      'Завершение',
    ]
    html +=
      '<p class="why">' +
      writing[s.subject - 1] +
      '</p>' +
      pairs([
        ['Место во фразе', position[s.intent - 1]],
        ['Второй голос', s.figure ? 'Поддержка' : 'Пауза'],
      ])
  }
  if (s.mode === 2 && !s.overlap) {
    const start = s.bar - (s.age_high % 4)
    const names = ['', 'Тема', 'Ответ', 'Опора', 'Ритм', 'Перебор', 'Духовой', 'Долгая нота']
    const design = [s.plan_a, s.plan_b, s.plan_c, s.plan_d]
    const phrase = design.map((role, index) => {
      const part = names[role]
      return index === s.age_high % 4 ? '<strong>' + part + '</strong>' : part
    })
    html += '<p class="why">План на такты ' + start + '–' + (start + 3) +
      '<br>' + phrase.join(' → ') + '</p>'
    if (s.return_touch > 0)
      html += '<p class="why">' +
        (s.bar === 1 ? 'Клавиши вступают мягко.' : 'После паузы клавиши входят мягче.') +
        ' На первой ноте приглушены атака и верхние гармоники.</p>'
  }
  if (s.bass_damping && s.overlap)
    html += '<p class="why">При смене баса приглушена атака. Низ продолжает звучать на той же доле.</p>'
  if (s.soften)
    html +=
      '<p class="why">Верхний голос нового трека уже вступил. Сейчас атака мягче, фильтр постепенно открывается.</p>'
  const groove = groovePhrase(s)
  if (groove) html += '<p class="why">' + groove + '</p>'
  if (s.habitat) {
    const call = ['', ' · птица', ' · сверчок'][s.wildlife]
    html +=
      '<p class="why">Природа · ' +
      landscapes[s.habitat - 1] +
      call +
      '. Отдельный ритм в паузах мелодии.</p>'
  }
  html += branch(s) + progression(view, s)
  if (s.mode === 2) {
    const source = styles[s.style],
      dest = styles[s.next_style - 1]
    if (s.overlap) {
      html +=
        '<p class="why">' +
        source +
        ' → ' +
        dest +
        '. ' +
        changes[s.junction] +
        ', такт ' +
        s.overlap +
        ' из ' +
        s.blend +
        '.</p>'
      html += '<div class="blend-table"><h5>Кто ведёт партии</h5>'
      for (const [i, title, owner, cut] of [
        [0, 'Бас', s.deck_low, s.bass_at],
        [1, 'Клавиши', s.deck_high, s.harmony_at],
        [2, 'Подголосок', s.deck_figure, s.figure_at],
      ]) {
        const taken = hit(s.owners, i)
        html +=
          '<div><span>' +
          title +
          '</span><strong>' +
          styles[owner] +
          '</strong><span>' +
          (taken ? 'с ' : 'на ') +
          (cut + 1) +
          (taken ? '-го' : '-м') +
          '</span></div>' +
          '<div class="blend-line" aria-hidden="true"><b data-width="' +
          (100 * cut) / s.blend +
          '"></b><i data-left="' +
          (100 * (s.overlap - 0.5)) / s.blend +
          '"></i></div>'
      }
      html +=
        '</div><p class="minor">' +
        [
          '',
          'Пока действует гармония уходящего трека.',
          'Связующее созвучие соединяет тональности треков.',
          'Поворот к тонике входящего трека.',
          'Вступила гармония следующего трека.',
        ][s.pivot] +
        '</p>'
    } else {
      html +=
        '<p class="why">' +
        source +
        '. ' +
        (s.cue === 0
          ? 'На следующей первой доле начинается переход.'
          : 'Переход к треку «' +
            styles[s.upcoming] +
            '» начнётся в такте ' +
            (s.bar + s.cue + 1) +
            '.') +
        '</p>'
      html += pairs([
        ['Трек в сете', s.record_id],
        ['Такт трека', s.age + 1],
        ['Длина трека', s.span + ' такт' + (s.span % 10 >= 2 && s.span % 10 <= 4 && Math.floor(s.span / 10) % 10 !== 1 ? 'а' : 'ов')],
        ['Сведение', s.blend + ' такт' + (s.blend === 4 ? 'а' : 'ов')],
        ['Мотив', s.motif + 1],
        ['Рисунок баса', s.rhythm + 1],
      ])
    }
    if (s.history)
      html +=
        '<p>Ритм вступления совпал с треком ' +
        s.repeated_id +
        '. В треке ' +
        s.record_id +
        ' секвенсор изменил ответ баса и клавиш.</p>'
    const other = s.first_patch !== s.main_patch
    html += details(
      'cast',
      'Инструменты трека',
      pairs([
        ['Бочка', pitch(s.kick_note)],
        ['Набор ударных', s.kit + 1],
        ['Темп', Math.round(s.bpm) + ' уд/мин'],
        ['Бас', names[s.low_patch]],
        [lane(s, 5), names[s.main_patch]],
        [lane(s, 6), names[s.reply_patch]],
      ]) +
        '<p>Тембр клавиш и набор ударных сверяются с предыдущим треком и с последним треком в этом стиле.</p>' +
        (other
          ? '<p>Первый вариант «' +
            names[s.first_patch] +
            '» уже звучал. Для той же партии выбран другой тембр.</p>'
          : '') +
        (s.overlap
          ? '<p>Показаны исполнители на этом шаге. Две записи хэта смешиваются по мере перехода.</p>'
          : ''),
    )
    if (s.queue_mix) html += '<p>Новая вариация ждёт окончания текущего перехода.</p>'
    html +=
      '<h5>Общая сетка</h5>' +
      [
        ['Бочка', s.drums],
        ['Бас', s.bass],
        [lane(s, 5), s.harmony],
        [lane(s, 6), s.figure],
      ]
        .map(([n, m]) => strip(n, m, s.step))
        .join('')
  } else if (s.mode === 3) {
    html +=
      '<p class="why">' +
      [
        'Тема и арпеджио используют один аккорд. Секвенсор заранее оставляет место для вступления темы.',
        'Арпеджио отступает на 16 тактов. Тема коротко возвращается в четырнадцатом.',
        'Начальный вопрос повторяется. В ответе меняются интервалы и задержка входа.',
      ][s.section] +
      '</p>'
    html += pairs([
      ['Часть', s.section + 1 + ' из 3'],
      ['Тембр темы', ['Медный', 'Хоровой', 'Струнный'][s.tone]],
      ['Аккорд', s.sustain ? 'Новая пара тактов' : 'Второй такт пары'],
      ['Верхний голос', s.transposed ? 'На октаву выше' : 'Основной регистр'],
      ['Арпеджио', gesture[s.gesture] || 'Пауза'],
    ])
    html += strip('Тема', s.harmony, s.step) + strip('Арпеджио', s.figure, s.step)
  } else {
    html +=
      '<p class="why">' +
      [
        'Мелодия и аккомпанемент читают одну восьмитактовую фразу.',
        'Ответ меняет направление и длину мелодии.',
        'Более свободный ритм оставляет место для контраста.',
        'Материал первой фразы возвращается к исходной гармонии.',
      ][s.section] +
      '</p>'
    html += pairs([
      ['Часть', s.section + 1 + ' из 4'],
      ['Окраска струнных', ['Тёмная', 'Светлая', 'Мягкий хор', 'С переливами'][s.tone]],
      ['Басовая педаль', s.pedal ? pitch(s.pedal) : 'Пауза'],
      [
        'Струнные',
        [s.held_a, s.held_b, s.held_c].filter(Boolean).map(pitch).join(' · ') || 'Пауза',
      ],
      ['Следующая опора', pitch(s.next_root)],
      ['Мелодия', s.lead ? names[s.main_patch] : 'Пауза'],
      [
        'Сопровождение',
        s.companion
          ? names[s.reply_patch]
          : s.lead === 4 && s.mode !== 1
            ? 'Та же партия'
            : 'Пауза',
      ],
    ])
    if (s.held_a)
      html += details(
        'timbre',
        'Что меняется внутри аккорда',
        '<p>Общие ноты переходят в следующий такт без новой атаки. В каждом голосе движутся шестнадцать полос обертонов.</p>' +
          (s.ripple
            ? '<p>У струнных звучат короткие затухающие резонансы. Сила по плану — ' +
              decimal(s.ripple, 3) +
              ' из 1. Они входят в тембр ноты и не занимают шаг сетки.</p>'
            : '<p>Новые короткие резонансы в этом такте отключены.</p>'),
      )
    if (s.intro)
      html +=
        '<p>Продолжается вступление. Осталось тактов вместе с этим — ' + s.intro + '.</p>'
    html += strip('Мелодия', s.harmony, s.step)
  }
  const prior = atIndex(view, indexOf(s) - s.step - 1)
  if (prior)
    html +=
      '<p class="minor">На границе тактов ' +
      (prior.chord === s.chord && prior.root === s.root
        ? 'сохранилась гармония ' + chord(s)
        : 'гармония сменилась с ' + chord(prior) + ' на ' + chord(s)) +
      '.</p>'
  html += details(
    'context',
    'Что влияет на исполнение',
    pairs([
      ['Энергия', decimal(s.energy)],
      ['Светлота', decimal(s.light)],
      ['Вариативность', decimal(s.variation)],
      ['Свинг', decimal(100 * s.swing, 1) + '%'],
      ['До следующего шага', ms((15 * s.ticks) / s.bpm)],
      ['Напряжение фразы', decimal(s.pressure)],
      ['Яркость по плану', decimal(s.shade)],
      ['Удаление по плану', decimal(s.perspective)],
      ...(s.actual
        ? [
            ['Яркость сейчас', decimal(s.shade_now)],
            ['Удаление сейчас', decimal(s.depth_now)],
          ]
        : []),
      ['Режим активен', decimal(s.glide, 1) + ' с'],
    ]),
  )
  return html
}
function filter(c) {
  if (!c.cut || (!c.roll && !c.bell)) return 'Обход'
  const shape = []
  if (Math.abs(c.roll) >= 0.0005) shape.push('НЧ · ' + decimal(c.roll, 3))
  if (Math.abs(c.bell) >= 0.0005)
    shape.push('Пик · ' + (c.bell > 0 ? '+' : '') + decimal(c.bell, 3))
  return shape.length ? hz(c.cut) + ' · ' + shape.join(' · ') : 'Обход'
}
function meter(label, frame) {
  return (
    '<div class="peak"><span>' +
    label +
    '</span>' +
    frame
      .map((peak, i) => {
        const db = 20 * Math.log10(peak)
        const text = Number.isFinite(db) && db >= -96 ? decimal(db, 1) : '−∞'
        return (
          '<div><span>' +
          (i ? 'R' : 'L') +
          '</span><i><b data-width="' +
          Math.min(100, Math.max(0, ((db + 72) / 72) * 100)) +
          '"></b></i><span>' +
          text +
          '</span></div>'
        )
      })
      .join('') +
    '</div>'
  )
}
function voiceReport(note, s) {
  if (!note.family) return ''
  const family = [
    '',
    'Мягкая атака',
    'Сухая атака',
    'Полый тон',
    'Плавное раскрытие',
    'Приглушённый корпус',
    'Открытый верх',
  ][note.family]
  const range = (n, low, high) => (n < -0.23 ? low : n > 0.23 ? high : 'Средняя')
  const params = [
    ['Атака', range(note.rise_shape, 'Быстрая', 'Плавная')],
    ['Жёсткость', range(note.edge, 'Низкая', 'Высокая')],
    ['Яркость', range(note.brightness, 'Низкая', 'Высокая')],
    ['Длина спада', range(note.ring, 'Малая', 'Большая')],
  ]
  const origin =
    s.mode === 2
      ? 'Параметры закреплены за игравшим треком. При сведении у каждой партии свой момент передачи.'
      : 'Этот характер выбран для всей композиции. У каждой ноты остаются свои сила и длительность.'
  const hold = [s.tie_a, s.tie_b, s.tie_c].filter(Boolean)
  const tie =
    note.row === 7 && hold.length
      ? '<p>Без повторной атаки продолжают звучать ' + hold.map(pitch).join(' · ') + '.</p>'
      : ''
  const release =
    s.damped && s.actual
      ? '<p>На этом шаге ускорено затухание прежних голосов. Затронуто слоёв — ' +
        s.damped +
        '.</p>'
      : ''
  return details(
    'timbre',
    'Тембр · ' + family,
    '<p>' + origin + '</p>' + pairs(params) + tie + release,
  )
}
function synthesis(voice) {
  const code = voice.instrument
  if (code === 0)
    return 'Язычок возбуждает столб воздуха. Давление и отражённая волна меняют открытие язычка.'
  if (code === 2)
    return 'Мягкий молоточек отклоняет язычок электропиано. Восемь колебаний складываются, а магнитный звукосниматель по-разному откликается на движение в обе стороны.'
  if (code === 47)
    return 'Два язычка фисгармонии на одной клавише настроены чуть по-разному. Давление мехов меняет проход воздуха через щель, корпус усиливает средние обертоны.'
  if ([3, 4, 5, 8].includes(code))
    return 'Модель отклика вычисляет развитие обертонов по высоте ноты и силе касания. В резонаторе до 28 составляющих.'
  if (code === 6)
    return 'У басовой струны 14 гармоник и четыре парных колебания. Педаль держит общий тон между тактами.'
  if ((code === 1 || code === 9) && voice.row === 7)
    return 'Три голоса, по шестнадцать полос обертонов у каждого. Удержанные высоты продолжают звучать без новой атаки.'
  if (code === 14) return 'Короткий щипок возбуждает набор резонаторов.'
  if (code === 15) return 'Синтезатор пропускает щипок через подвижный фильтр.'
  if (code === 16) return 'Высоту и атаку электропиано формирует фазовая модуляция.'
  if (code === 17)
    return (
      ([
        '',
        'Сдвоенная струна.',
        'Две пары с фазовой модуляцией.',
        'Нелинейный язычок.',
        'Широкий струнный голос.',
        'Приглушённая пульсация.',
        'Открытый голос с обертонами.',
      ][voice.family] || '') + ' Нажим меняет яркость во время звучания ноты.'
    )
  if (code === 18)
    return 'Три голоса с разным нажимом. Рассеянный струнный слой вступает через 170 мс. Общие ноты переходят между аккордами без повторной атаки.'
  if (code === 19)
    return 'Одна низкая педаль. Нажим меняет её яркость и время затухания. При переходе бас остаётся в центре.'
  return ''
}
function signal(view, s, row) {
  const notes = s.notes.filter((n) => n.row === row)
  const first = notes[0]
  const layers = s.layers.filter((n) => n.row === row)
  const held = first ? [] : holding(view, s, row)
  const prev =
    held[0]?.from != null ? atIndex(view, held[0].from) : nextAttack(view, s, -1, row)
  const route = first?.bus ?? held[0]?.bus
  let html = '<h4>' + (first ? names[first.instrument] : lane(s, row)) + '</h4>'
  if (first) {
    const samples = layers.some((n) => !n.model)
    const source = !samples
      ? 'Синтез'
      : layers.some((n) => n.model)
        ? 'Синтез и локальные сэмплы'
        : 'Локальные сэмплы'
    html += '<div class="subtitle">' + source + ' · ' + origin(view, s, row) + '</div>'
    html += '<div class="signal-chain">'
    html += '<section><h5>Источник</h5>'
    html += voiceReport(first, s)
    if (s.rejected)
      html +=
        '<p>Для части звуков на этом шаге не хватило свободных голосов. Показаны команды партитуры.</p>'
    if (layers.length) {
      html +=
        pairs([
          ['Жест партии', relative(first.placement)],
          ['Первая атака', relative(Math.min(...layers.map((n) => n.delay)) - s.preroll)],
          ...(s.aperture && row === 2 ? [['Открытие хэта', decimal(s.aperture)]] : []),
        ]) +
        '<p class="minor">Отсчёт от шага со свингом. Отдельные слои могут вступать чуть позже.</p>'
      for (const [i, n] of layers.entries()) {
        html += details(
          'layer' + i,
          (n.note ? pitch(n.note) + ' · ' : '') +
            (n.model
              ? [
                  '',
                  'Два расстроенных голоса и октава',
                  'Переменная ширина импульса',
                  'Низкий треугольный тон с атакой',
                  'Прямоугольная волна с октавой',
                  'Нелинейный язычок',
                  'Два голоса с фазовой модуляцией',
                  'Сдвоенная струна с короткой атакой',
                  'Два язычка с общей атакой',
                  'Щипок с нечётными обертонами',
                  'Щипок с затухающей модуляцией',
                  'Мягкая медь с нарастанием',
                  'Медный голос с вибрато',
                  'Струна с затухающими обертонами',
                  'Широкий унисон с меняющимся резонансом',
                  'Струна с жёстким медиатором',
                  'Мембрана бочки с затухающими обертонами',
                  'Мягкая струна с касанием у грифа',
                  'Басовая струна под пальцем',
                  'Резонанс корпуса баса',
                ][n.model]
              : n.file),
          pairs([
            ...(n.model
              ? [['Частота', hz(440 * n.rate)]]
              : [
                  ...(n.center > 0 ? [['Строй записи', decimal(n.center) + ' MIDI']] : []),
                  ['Скорость', '×' + decimal(n.rate, 4)],
                ]),
            ...(n.exciter_mix
              ? [
                  ['Тембр от атаки', {
                    4: 'Прямоугольная волна с октавой',
                    6: 'Два голоса с фазовой модуляцией',
                    8: 'Два слегка расстроенных голоса',
                  }[n.exciter_model]],
                  ['Доля синтеза', decimal(100 * n.exciter_mix, 0) + '%'],
                ]
              : []),
            ...(n.sounding && n.sounding !== n.note
              ? [['Звучит в регистре', pitch(n.sounding)]]
              : []),
            ['От шага', relative(n.delay - s.preroll)],
            ['Атака', ms(n.attack)],
            ...(n.bend ? [['Подъезд к ноте', decimal(n.bend * 100, 0) + ' центов']] : []),
            ['Удержание', ms(n.gate)],
            ...(n.relax
              ? [
                  ['Спад после атаки', ms(n.bloom)],
                  ['Остаток уровня', decimal(100 * (1 - n.relax), 0) + '%'],
                ]
              : []),
            ...(n.model ? [] : [
              ['Начало чтения WAV', ms(n.read_from)],
              ['Доступно в записи', ms(n.available)],
            ]),
            ['Затухание', ms(n.release)],
            ['Панорама', pan(n.pan)],
            ['Фильтр', hz(n.hz) + ' + ' + hz(n.range)],
            ['Время закрытия', ms(n.close)],
            ...(n.band ? [['Доля полосового фильтра', decimal(n.band)]] : []),
            ...(n.even_response
              ? [
                  ['Чётные обертоны', decimal(n.even_response, 2)],
                  ['Нечётные обертоны', decimal(n.odd_response, 2)],
                ]
              : []),
            ...(n.exciter_mix ? [['Доля синтеза от удара', decimal(n.exciter_mix, 2)]] : []),
            ...(n.pickup_hz
              ? [
                  [
                    n.file.startsWith('tx-fm-') ? 'Резонанс FM' : 'Резонанс язычка',
                    hz(n.pickup_hz),
                  ],
                  ['Вклад полосы', decimal(n.pickup_gain, 2)],
                ]
              : []),
            ...(n.contact_point
              ? [
                  ['Точка касания', decimal(n.contact_point * 100, 1) + '% длины струны'],
                  ['Нажим', decimal(n.contact_force)],
                  ['Яркость касания', decimal(n.contact_edge)],
                ]
              : []),
            ...(n.pickup_frames
              ? [
                  ['Второй съём', n.pickup_frames + ' отсч.'],
                  ['Коэффициент', decimal(n.pickup_amount, 2)],
                ]
              : []),
            ['Насыщение', decimal(n.drive)],
            ['Уровень', decimal(n.level, 4)],
          ]) +
            '<p>Указаны основная частота среза и диапазон её движения при открытии фильтра.</p>',
        )
      }
    } else {
      html +=
        '<p>' +
        names[first.instrument] +
        (first.note ? ' · ' + notes.map((n) => pitch(n.note)).join(' ') : '') +
        '</p>'
      if (synthesis(first)) html += '<p class="minor">' + synthesis(first) + '</p>'
    }
    html += details(
      'notes',
      'Команды секвенсора',
      notes
        .map((n) =>
          pairs([
            ...(n.note
              ? [
                  ['Нота', pitch(n.note) + ' · ' + n.note + ' MIDI'],
                  ['Частота', hz(440 * 2 ** ((n.note - 69) / 12))],
                  ...(n.units ? [['В партитуре', duration(n.units)]] : []),
                  ...(n.seconds ? [['Удержание', ms(n.seconds)]] : []),
                  ...(n.fall
                    ? [[n.role === 1 ? 'Отпускание' : 'Время спада', ms(n.fall)]]
                    : []),
                  ['Динамика', decimal(n.velocity, 3)],
                  ['Тембр', decimal(n.tone, 3)],
                  ...(n.rise ? [['Атака', ms(n.rise)]] : []),
                  ...(n.delay ? [['Задержка', ms(n.delay)]] : []),
                ]
              : []),
            ['Уровень', decimal(n.level, 4)],
          ]),
        )
        .join(''),
    )
    html += '</section>'
  } else {
    html +=
      '<p class="why">' +
      (held.length
        ? 'По партитуре продолжается ' + held.map((n) => pitch(n.note)).join(' · ') + '. '
        : '') +
      'Здесь нет новой команды инструменту.</p>'
    if (prev)
      html +=
        '<button class="leap" data-jump="' +
        indexOf(prev) +
        '" data-row="' +
        row +
        '">К началу звука · такт ' +
        prev.bar +
        ', шаг ' +
        (prev.step + 1) +
        arrow +
        '</button>'
    html += '<div class="signal-chain">'
  }
  if (route !== undefined) {
    html += '<section><h5>Шина · ' + buses[route] + '</h5>'
    if (s.channels) {
      const ch = s.channels[route]
      html += pairs([
        ['Уровень', decimal(ch.level)],
        ['Фильтр', filter(ch)],
        ['Смещение', pan(ch.pan)],
      ])
      html +=
        '</section><section><h5>Сцена</h5>' +
        pairs([
          ['Расстояние', decimal(ch.distance)],
          ['Перекрёстный посыл', decimal(ch.crossed)],
          ...(ch.drum_room ? [['Короткая комната ударных', decimal(ch.drum_room)]] : []),
          ...(ch.contact_send > 0.001 ? [['Отражение хлопка и хэта', decimal(ch.contact_send)]] : []),
          ['Полоса прямого сигнала', hz(ch.low) + ' – ' + hz(ch.high)],
          ['Низ в отражениях', 'ослабление до ' + hz(ch.wall_low)],
          ['Яркость отражений', decimal(ch.wall_focus)],
          ['Расчётное затухание середины', decimal(s.hall_body) + ' с'],
          ['Расчётное затухание верха', decimal(s.hall_air) + ' с'],
        ])
      html +=
        '<div class="send-branches">' +
        [
          ['Прямой', ch.direct],
          ['Стены', ch.early],
          ['Зал', ch.late],
          ['Эхо', ch.delay],
        ]
          .map(([k, value]) => '<span>' + k + '<b>' + decimal(value) + '</b></span>')
          .join('') +
        '</div>'
    }
    html += '</section>'
  }
  html += '<section><h5>Стереовыход</h5>'
  if (s.channels) {
    if (s.dry)
      html +=
        '<p>Включено сравнение с сигналом до сцены. Доля прямого сигнала меняется вместе с переключателем.</p>'
    if (s.solo)
      html +=
        '<p>Выбран отдельный голос. ' +
        (s.manual ? 'Его пробная фраза звучит вне сетки.' : 'Сетка сохраняет все партии.') +
        '</p>'
    html += pairs([
      ['Мастер-фильтр', filter(s.channels[8])],
      ['Ширина', decimal(s.width)],
      ['Частота потока', hz(s.rate)],
    ])
    if (s.peaks) {
      const previousStep = s.step || 16
      html +=
        '<p class="minor">Пики в dBFS за завершённый шаг ' +
        previousStep +
        (s.step ? '' : ' предыдущего такта') +
        ', до общей громкости.</p>'
      html += meter('Мастер', s.peaks[12])
      html += details(
        'levels',
        'Шины и посылы',
        buses
          .concat(['Прямой', 'Ранние отражения и стереозадержка', 'Зал', 'Эхо'])
          .map((label, i) => meter(label, s.peaks[i]))
          .join(''),
      )
    } else
      html += view.preview && s.mode === 2
        ? '<p class="minor">В разборе без звука рассчитаны партии и фильтры. Измеренные пики появятся при воспроизведении.</p>'
        : '<p class="minor">Для пиков нужен один целиком измеренный шаг перед этой точкой.</p>'
  } else
    html +=
      '<p>Маршрут намечен. Уровни и фактические фильтры появятся при исполнении шага.</p>'
  return html + '</section></div>'
}
export function report(tab, view, slot, row) {
  let html = { choice, form, signal }[tab](view, slot, row)
  const event = slot.notes.find((n) => n.row === row)
  if (event && slot.channels?.[event.bus]?.level === 0)
    html += '<p>Команда записана, но уровень этой шины равен нулю.</p>'
  if (slot.bridge_1 && (tab === 'signal' || tab === 'form')) {
    const pitches = [slot.bridge_1, slot.bridge_2, slot.bridge_3, slot.bridge_4]
      .filter(Boolean)
      .map(pitch)
    html +=
      '<p class="minor">Вне сетки, на ' +
      decimal(slot.bridge_at, 2) +
      ' с, при смене режима вступили ' +
      pitches.join(', ') +
      '.</p>'
  }
  return html
}

// Four paths leave the chosen strip. Separate those routing gains from
// readings at the combined output, where every track and its tails meet.
export function routing(view, s, row) {
  const first = s.notes.find((n) => n.row === row) ?? holding(view, s, row)[0]
  const bus = first?.bus
  const strip = s.channels?.[bus]
  const levels = strip ? [strip.direct, strip.early, strip.late, strip.delay] : null
  const intro = strip
    ? 'Коэффициенты посылов выбранной шины на этом шаге.'
    : s.actual
      ? 'На выбранном шаге нет новой ноты. Показана общая сцена.'
      : 'Маршрут рассчитан. Коэффициенты появятся при исполнении шага.'
  const offsets = [16, 48, 80, 112]
  const path = offsets
    .map((y, i) => {
      const weight = levels?.[i]
      const mode = !levels ? 'forecast' : weight > 0 ? 'connected' : 'silent'
      return (
        '<path class="' +
        mode +
        '" d="M150 64 C190 64 180 ' +
        y +
        ' 224 ' +
        y +
        '" stroke-width="' +
        (weight > 0 ? Math.min(4, 1 + weight) : 1) +
        '"/>'
      )
    })
    .join('')
  const input = bus === undefined ? 'Все шины' : buses[bus]
  const sends = ['Прямой', 'Стены', 'Зал', 'Эхо']
    .map(
      (name, i) =>
        '<div><span>' +
        name +
        '</span><b>' +
        (levels ? decimal(levels[i]) : '—') +
        '</b></div>',
    )
    .join('')
  const title = s.peaks
    ? 'Сумма всех партий за шаг ' +
      (s.step || 16) +
      (s.step ? '' : ' прошлого такта') +
      ' в dBFS, до громкости плеера.'
    : s.actual
      ? 'Пики появятся после полного шага измерений.'
      : 'Будущие уровни не измерены.'
  return (
    '<h5>Сигнал на сцене</h5><p>' +
    intro +
    '</p>' +
    '<div class="signal-map">' +
    '<svg viewBox="0 0 660 128" preserveAspectRatio="none" aria-hidden="true">' +
    path +
    '<path d="M385 16 C420 16 410 56 464 56 M385 48 Q408 48 417 64 T464 72 M385 80 Q416 80 426 72 T464 64 M385 112 C410 112 414 96 414 72 M414 57 Q407 72 385 80"/></svg>' +
    '<div><span>Шина</span><strong>' +
    input +
    '</strong></div><div class="branch-values">' +
    sends +
    '</div>' +
    '<div class="output-sum">' +
    (s.peaks ? meter('Мастер', s.peaks[12]) : '<strong>Мастер</strong><span>Стерео</span>') +
    '</div>' +
    '</div><p>' +
    title +
    '</p>'
  )
}
