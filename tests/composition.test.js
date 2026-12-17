import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { offline, profile } from './offline.js'
import { traceReader, Timeline, barStart, around } from '../web/trace.js'
import { reading, outline, landmark } from '../web/composition.js'
import { explain, holding } from '../web/decisions.js'
import { report } from '../web/inspect-report.js'

const reader = traceReader(
  await WebAssembly.instantiate(
    new WebAssembly.Module(
      readFileSync(
        new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
      ),
    ),
  ),
)
function testRun(mode, check = () => {}, seed = 782357) {
  const trace = new Timeline(reader)
  const synth = offline({
    mode,
    seed,
    report(packet) {
      if (packet.type !== 'trace') return
      const s = trace.accept(packet)
      if (!s.step) {
        const f = outline(trace, s)
        assert(f.first <= s.bar && f.last >= s.bar)
        assert.equal(f.part.index, s.segment)
        assert(s.pressure >= 0 && s.pressure <= 1)
        assert(!f.parts.some((p) => p.start > p.end))
        assert(
          !reading(f)
            .join('')
            .match(/undefined|NaN/),
        )
        const p = landmark(f.line)
        assert(Number.isInteger(p.row) && p.slot)
        check(s, f)
      }
    },
  })
  synth.send('trace', true)
  const to = (bar) => {
    for (let i = 0; i < 375 * 7 * bar && trace.head.bar < bar; i++) synth.run()
    assert.equal(trace.head.bar, bar)
  }
  return { to, synth, trace }
}
test('the overview traces a real omitted note, a bass answer and a resolution without pretending to know future notes', () => {
  const { trace, to } = testRun(2)
  to(2)
  const together = outline(trace, trace.head)
  assert.equal(landmark(together.line).row, 6)
  assert.equal(landmark(together.line).slot.step, 2)
  assert.match(reading(together)[1], /G3.*шага 2.*шаге 3.*E♭3.*C2/)
  to(3)
  const planned = outline(trace, trace.head)
  const bass = landmark(planned.line)
  assert.equal(bass.row, 4)
  assert.equal(bass.slot.bass_from, 14)
  assert.equal(bass.slot.step, 10)
  assert.equal(bass.slot.notes.find((n) => n.row === 4).note, 43)
  assert.deepEqual(planned.line[0].motifLine, planned.theme)
  assert(planned.line.every((s) => s.keys_rest && !s.harmony && !s.figure))
  assert.match(reading(planned)[1], /E♭3.*6.*E♭2.*G3.*11.*G2/)
  assert.equal(planned.line[5].bass_from, 10)
  assert.match(explain(planned.line[5], 4), /из такта 1, шаг 10/)
  assert.match(explain(bass.slot, 4), /из такта 1, шаг 14/)
  assert.match(report('form', trace, bass.slot, 4), /План на такты 1–4.*Тема → Ответ → <strong>Ритм/)
  to(5)
  assert.equal(reading(outline(trace, trace.head))[0], 'Повтор мотива')
  const firstAfterRest = trace.bars.get(5).find((s) => s.notes.some((n) => n.row === 5))
  assert.equal(firstAfterRest.return_touch, 1)
  assert.match(report('form', trace, firstAfterRest, 5), /После паузы клавиши входят мягче/)
  to(21)
  const frozen = trace.freeze()
  const now = outline(frozen, frozen.head)
  assert.equal(now.bar, 21)
  assert.equal(now.source, 1)
  assert.equal(now.last, 48)
  assert.equal(now.part.name, 'Ожидание')
  assert.equal(now.current.omitted, 14)
  assert.equal(now.current.figure, 0)
  assert.equal(now.theme[13], 55)
  const point = landmark(now.line)
  assert.equal(point.row, 5)
  assert.equal(point.slot.step, 13)
  assert(!point.slot.notes.some((n) => n.row === 5))
  assert.match(explain(point.slot, 5), /обрывается/)
  assert.match(reading(now)[1], /G3.*G1.*23/)
  assert.equal(now.line[15].bass_rule, 10)
  const future = outline(frozen, frozen.head, 23)
  assert.equal(future.current, null)
  assert.equal(future.line, null)
  const start = around(frozen, 1)
  const beginning = start.bars.get(1)
  assert(beginning.every((n) => n.actual === 1))
  assert.deepEqual(
    beginning.map((n) => Math.max(0, ...n.notes.filter((v) => v.row === 5).map((v) => v.note))),
    now.theme,
  )
  const signature = JSON.stringify(beginning)
  to(26)
  const answer = outline(trace, trace.head, 23)
  assert.equal(answer.current.wait_from, 21)
  assert.equal(answer.current.answer_at, 6)
  assert.equal(answer.current.figure, 0)
  assert.match(reading(answer)[0], /два такта/)
  assert.equal(landmark(answer.line).slot.notes.find((n) => n.row === 5).note, 55)
  assert.equal(outline(trace, trace.head, 25).current.edit, 4)
  assert.equal(outline(frozen, frozen.head, 23).current, null)
  to(51)
  const second = outline(trace, trace.head)
  assert.equal(second.first, 49)
  assert.equal(second.last, 96)
  assert.notDeepEqual(
    second.parts.map((p) => p.role),
    now.parts.map((p) => p.role),
  )
  assert.equal(JSON.stringify(around(trace, 1).bars.get(1)), signature)
  assert.equal(around(trace, 1).bars.get(1)[3].channels.length, 9)
  to(132)
  assert.equal(trace.bars.size, 9)
  assert.equal(trace.archive.size, 131)
  assert.equal(barStart(trace, 1).bar, 1)
  assert.equal(JSON.stringify(around(trace, 1).bars.get(1)), signature)
  assert.equal(JSON.stringify(around(frozen, 1).bars.get(1)), signature)
})
test('Neon shows a carried voice, then a single landing without repeating the bass', () => {
  const { trace, to } = testRun(3)
  to(6)
  const f = outline(trace, trace.head, 5)
  const { slot, row } = landmark(f.line)
  assert.equal(row, 7)
  assert.equal(slot.step, 2)
  assert.equal(slot.held_from, 56)
  assert.equal(slot.held_to, 55)
  const opening = f.line[0]
  // E-flat was tied, A-flat is the suspension. Only D is new.
  assert.deepEqual([opening.tie_a, opening.tie_b, opening.tie_c], [51, 0, 0])
  assert.deepEqual(
    holding(trace, opening, 7).map((n) => n.note),
    [51, 56],
  )
  assert.deepEqual(
    opening.notes.filter((n) => n.row === 7).map((n) => n.note),
    [62],
  )
  assert.deepEqual(
    holding(trace, slot, 7).map((n) => n.note),
    [51, 62],
  )
  assert.deepEqual([slot.held_a, slot.held_b, slot.held_c], [51, 55, 62])
  assert.deepEqual(
    slot.notes.map((n) => n.note),
    [55],
  )
  assert.match(explain(slot, 7), /Меняется один голос/)
  assert.match(reading(f)[1], /A♭3.*G3/)
  to(10)
  const under = outline(trace, trace.head, 9)
  const answer = landmark(under.line)
  assert.deepEqual([answer.row, answer.slot.step], [6, 11])
  assert.match(reading(under)[1], /C5.*шага 9.*G4/)
  assert.match(report('choice', trace, under.current, 7), /У темы в двух тактах.*C5/)
  assert.equal(under.current.voicing.protected, 1 << (72 - 57))
  assert.match(report('choice', trace, answer.slot, 6), /К ноте C5 · шаг 9/)
  const rest = trace.bars.get(10)[1]
  assert.equal(rest.line_prior, 1)
  assert.equal(rest.line_pitch, 72)
  assert(!rest.notes.some((n) => n.row === 6))
  assert.match(explain(rest, 6), /C5.*шага 9 такта 9.*пустым/)
})
test('the short sleep answer keeps its costs through a daylight tempo change', () => {
  const { trace, synth, to } = testRun(1, undefined, 3194661)
  to(14)
  const before = trace.bars.get(14)[13]
  const planned = trace.bars.get(15)[5]
  assert.doesNotMatch(report('choice', trace, before, 5), /При близких вступлениях/)
  assert.equal(planned.actual, 0)
  synth.send('params', profile(1, 1))
  to(16)
  const answer = trace.bars.get(15)[5]
  assert.notEqual(answer.bpm, planned.bpm)
  assert.deepEqual(answer.choices, planned.choices)
  const r = answer.choices[0]
  assert.deepEqual([r.previous, r.pitch, r.repeat, r.weight, answer.sync_at], [69, 67, 20, 7, 0])
  assert.deepEqual([r.price, r.third, r.cost3], [12, 69, 20])
  assert.match(report('choice', trace, answer, 5), /При близких вступлениях.*20.*четырёх.*7/)
})

test('quiet returns recall the first heard call and never create a sleep syncopation', () => {
  for (const mode of [0, 1]) {
    const { trace, to } = testRun(mode, (s) => {
      if (mode === 1) assert.equal(s.sync_at, 0)
    })
    if (mode === 0) {
      to(3)
      const joint = outline(trace, trace.head)
      const { slot, row } = landmark(joint.line)
      assert.deepEqual([row, slot.step, slot.reply_from, slot.reply_key], [6, 8, 7, 70])
      assert.match(reading(joint)[1], /B♭4.*шага 7.*шаге 9.*G4.*E♭2/)
      assert.match(report('choice', trace, slot, 6), /раньше мелодии.*К ноте B♭4 · шаг 7/)
      assert(!joint.line[0].notes.some((n) => n.row === 6))
      to(5)
      const sync = trace.bars.get(5)[2]
      assert.equal(sync.sync_at, 3)
      assert.doesNotMatch(report('choice', trace, sync, 5), /При близких вступлениях/)
    } else {
      to(10)
      const entry = outline(trace, trace.head, 9)
      assert.match(reading(entry)[1], /B♭3.*шага 10/)
      assert.deepEqual(holding(trace, entry.current, 7).map((n) => n.note), [51, 67])
      assert.deepEqual(entry.current.notes.filter((n) => n.row === 7).map((n) => n.note), [55])
      assert(!entry.line.some((t) => t.figure || t.reply_target))
      assert.match(report('choice', trace, trace.head, 7), /К ноте B♭3 · такт 9 · шаг 10/)
      assert.equal(trace.head.line_prior, 1)
    }
    to(26)
    const f = outline(trace, trace.head, 25)
    assert.equal(f.count, 32)
    assert.equal(f.source, mode === 0 ? 5 : 9)
    assert.equal(f.current.edit, 4)
    if (mode === 0) {
      assert.deepEqual(f.theme.filter(Boolean), [68, 72, 75])
      assert.match(reading(f)[1], /A♭4.*G4/)
      const first = landmark(f.line).slot
      assert.match(explain(first, 5), /В такте 5.*A♭4/)
      assert.match(report('choice', trace, first, 5), /В исходной фразе/)
    } else {
      assert.equal(f.line.flatMap((s) => s.notes).filter((n) => n.row === 5).length, 1)
      assert.equal(landmark(f.line).slot.notes.find((n) => n.row === 5).note, f.theme.find(Boolean))
    }
  }
})
test('the inspector separates the swung grid, the hand and the attack of each sample', () => {
  const { trace, to } = testRun(2)
  to(12)
  const notes = [...trace.bars.values()].flat()
  for (const s of notes) {
    if (!s.actual) continue
    for (const n of s.notes) {
      if (!n.row) {
        assert.equal(n.placement, 0)
        assert.equal(s.preroll, 0)
      }
      assert(n.delay >= 0 && n.placement >= -s.preroll)
      if (n.row === 2) assert(s.aperture > 0 && s.aperture <= 1)
    }
  }
  for (const sign of [-1, 1]) {
    const s = notes.find((x) => x.actual && x.notes.some((n) => n.placement * sign > 0.0005))
    const n = s.notes.find((x) => x.placement * sign > 0.0005)
    const html = report('signal', trace, s, n.row)
    assert.match(html, sign < 0 ? /раньше на/ : /позже на/)
    assert.match(html, /Первая атака/)
  }
})

test('a two-bar pickup refers to its actual ending across the break', () => {
  const { trace, to } = testRun(2, undefined, 3194661)
  to(3)
  const tie = outline(trace, trace.head)
  assert.deepEqual([tie.current.tie_from, tie.current.tie_pitch], [13, 57])
  assert.equal(tie.current.harmony | tie.current.figure, 0)
  assert.equal(tie.current.keys_rest, 0)
  assert.match(reading(tie)[1], /A3.*13.*такта 2/)
  assert.match(reading(outline(trace, trace.head, 2))[0], /на два такта/)
  assert.deepEqual(holding(trace, tie.current, 5).map((n) => n.note), [57])
  assert.deepEqual(holding(trace, tie.line[5], 5), [])
  assert.match(report('choice', trace, tie.current, 5), /в такте 2 на шаге 13.*держится/)
  to(21)
  const question = outline(trace, trace.head)
  const { postponed_step, postponed_pitch } = question.current
  assert.deepEqual([postponed_step, postponed_pitch], [13, 57])
  assert.match(reading(question)[1], /такте 2.*13.*A3.*23/)
  assert.equal(question.current.figure, 0)
  assert.equal(landmark(question.line).slot.step, 10)
  to(23)
  const resolve = outline(trace, trace.head)
  const note = landmark(resolve.line).slot
  assert.match(explain(note, 5), /такте 2, шаг 13.*A3/)
  assert.match(reading(resolve)[1], /21.*A3.*5/)
  to(26)
  const sounding = (bar) =>
    trace.bars.get(bar).flatMap((s) => s.notes.filter((n) => n.row === 5).map((n) => [s.step, n.note]))
  assert.deepEqual(sounding(25), [[10, 52], [10, 55], [10, 60]])
  assert.deepEqual(sounding(26), [[3, 52], [3, 59], [12, 57]])
  assert.doesNotMatch(report('choice', trace, trace.bars.get(26)[12], 5), /C-1|undefined|NaN/)
})
