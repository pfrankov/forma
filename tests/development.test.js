import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { offline, profile } from './offline.js'
import { traceReader, Timeline, around, barStart, scoreHorizon } from '../web/trace.js'
import { explain, lanes, names, holding } from '../web/decisions.js'
import { report } from '../web/inspect-report.js'
import { outline, reading } from '../web/composition.js'

const module = new WebAssembly.Module(
  readFileSync(new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url)),
)
const rate = 48000
const take = (dsp, reader, length) =>
  new Float32Array(dsp.memory.buffer, dsp.trace_snapshot(1), length * reader.stride).slice()

function preview(seed) {
  const instance = new WebAssembly.Instance(module)
  const dsp = instance.exports
  new Float32Array(dsp.memory.buffer, dsp.parameters(), dsp.parameter_count()).set(profile(2))
  dsp.init(rate, seed)
  const reader = traceReader(instance)
  const history = new Timeline(reader, true)
  const next = () => {
    assert.equal(dsp.trace_bar(), 1)
    const values = take(dsp, reader, history.head ? 48 : 32)
    history.accept({ values, step: 0, rate })
  }
  return {
    history,
    through(bar) {
      while (!history.head || history.head.bar <= bar) next()
      return around(history.freeze(), bar).bars.get(bar)
    },
  }
}

test('the whole long form is available until the 256-bar window rolls, without altering a snapshot', () => {
  assert.equal(scoreHorizon, 256)
  const p = preview(5691)
  p.through(scoreHorizon - 1)
  const frozen = p.history.freeze()
  const signature = JSON.stringify(around(frozen, 1).bars.get(1))
  assert(barStart(frozen, 1))
  assert(barStart(frozen, 232))
  p.through(scoreHorizon)
  assert.equal(barStart(p.history, 1), undefined)
  assert.equal(p.history.archive.size, scoreHorizon - 1)
  assert.equal(barStart(p.history, 2).bar, 2)
  assert.equal(JSON.stringify(around(frozen, 1).bars.get(1)), signature)
})

test('the silent worker and the production renderer write identical performed bars', () => {
  for (const seed of [15014, 10237, 5312, 782357]) {
    const { node, run } = offline({ mode: 2, seed })
    const dsp = node.dsp
    const reader = traceReader({ exports: dsp })
    const silent = preview(seed)
    let bar = 0
    for (let i = 0; i < 375 * 13 && bar < 5; i++) {
      run()
      if (!dsp.score_step() || (dsp.pulse_position() & 15)) continue
      const n = (dsp.pulse_position() >>> 4) - 1
      if (n <= bar) continue
      assert.equal(n, ++bar)
      const values = take(dsp, reader, 48)
      const silentBar = silent.through(bar)
      for (const frame of silentBar) {
        const live = reader.decode(values, (32 + frame.step) * reader.stride, rate)
        assert.equal(frame.peaks, null)
        for (const key of ['elapsed', 'swing', 'bpm', 'bar', 'step', 'notes', 'choices', 'layers',
          'figure_pitch', 'figure_return', 'joined_notes', 'path_draw', 'harmony', 'drums', 'bow', 'chord', 'voicing',
          'channels']) {
          assert.deepEqual(frame[key], live[key], [seed, bar, frame.step, key].join('/'))
        }
      }
    }
    assert.equal(bar, 5)
  }
})

test('the delayed eighth crosses the bar without a phantom attack, the low note spans two bars', () => {
  const p = preview(15014)
  const opening = p.through(1)
  const next = p.through(2)
  assert(opening.every(s => s.ground === 1 && !s.drums && !s.harmony && !s.bass))
  assert.equal(opening[0].bpm, 115)
  assert.equal(opening[0].first_kick, 385)
  assert.equal(opening[3].figure_origin, 1)
  assert.equal(opening[3].figure_pitch, opening[0].notes[0].note)
  assert.equal(next[1].figure_pitch, opening[14].notes[0].note)
  assert(!next[1].notes.length)
  assert.match(explain(next[1], 6), /предыдущего такта/)
  const low = p.through(9)[0].notes.find(n => n.row === 4)
  assert.equal(low.units, 64)
  assert.equal(low.note, 38)
  const after = p.through(10)[4]
  assert.equal(holding(p.history, after, 4)[0].note, low.note)
  assert.equal(p.through(24)[0].drums, 0)
  assert.equal(p.through(25)[0].drums, 0x1111)
})

test('one scored pedal gesture owns the pickup, the two rests and the late octave', () => {
  const p = preview(10237)
  const opening = p.through(1)[0]
  assert.equal(opening.bpm, 150)
  assert.equal(opening.ground, 2)
  assert.equal(opening.root, 31)
  assert.equal(opening.drums, 0x1011)
  assert.equal(opening.harmony | opening.figure | opening.bow, 0)
  assert(opening.layers.some(n => n.row === 0 && n.model === 16))
  assert.equal(p.through(2)[0].backbeat, 0x100)
  assert.equal(p.through(2)[0].drums, 0x4000)
  const head = p.through(9)
  assert.deepEqual(head[0].notes.filter(n => n.row === 5).map(n => n.note), [55])
  assert.equal(head[2].notes.find(n => n.row === 5).note, 50)
  const contact = head[2].layers.filter(n => n.row === 5)
  assert.equal(contact.length, 2)
  assert(contact.every(n => n.contact_point > 0 && n.contact_point < 0.5 && n.contact_force > 0))
  assert.notEqual(contact[0].contact_point, contact[1].contact_point)
  assert.match(report('signal', p.history, head[2], 5), /Точка касания/)
  assert.equal(head[0].figure | head[0].bow | head[0].figure_delay, 0)
  assert(head[0].joined_notes & (1 << 10))
  assert.equal(head[10].notes.find(n => n.row === 5).units, 8)
  assert(!head[12].notes.some(n => n.row === 5))
  assert.equal(holding(p.history, head[12], 5)[0].note, 50)
  assert.match(explain(head[12], 5), /Повторного щипка нет/)
  assert.match(report('choice', p.history, head[10], 5), /высота/)
  const turn = p.through(12)
  const d = turn[8].notes.find(n => n.row === 5)
  const eb = turn[10].notes.find(n => n.row === 5)
  assert.equal(d.note, 50)
  assert.equal(eb.note, 51)
  assert(turn[8].elapsed + d.delay + d.seconds + 0.08 < turn[10].elapsed + eb.delay)
  assert.match(explain(turn[10], 5), /Переходная/)
  const s = p.through(49).find(s => s.bow & (1 << s.step))
  assert(s)
  const notes = s.notes.filter(n => n.row === 7)
  assert.equal(notes.length, 1)
  assert.equal(s.voicing.low, notes[0].note)
  assert.equal(s.bow & (s.figure | s.harmony), 0)
  assert(s.layers.some(layer => layer.file?.startsWith('violin-')))
  assert.match(report('choice', p.history, s, 7), /Голоса вместе/)
  assert.match(report('signal', p.history, s, 7), /violin-/)
  assert.equal(holding(p.history, p.through(50)[1], 7)[0].note, notes[0].note)
  const first = p.through(105)[0]
  assert.equal(first.drums, 0)
  assert(first.harmony && first.hats && first.backbeat)
  const end = p.through(152)[8]
  const held = end.notes.find(n => n.row === 5)
  const second = p.through(153)[0]
  assert.equal(second.drums | second.backbeat | second.hats | second.harmony | second.figure | second.bow, 0)
  assert.equal(holding(p.history, second, 5)[0].note, held.note)
  assert.match(explain(second, 5), /затихает/)
  const pickup = p.through(160)[12]
  const crossing = pickup.notes.find(n => n.row === 6)
  assert.equal(crossing.note, 62)
  assert.equal(crossing.units, 24)
  assert.match(explain(pickup, 6), /Затакт/)
  assert.equal(reading(outline(p.history, pickup))[0], 'Затакт к теме')
  const repeat = p.through(161)
  assert.equal(holding(p.history, repeat[0], 6)[0].note, crossing.note)
  assert(!repeat[0].notes.some(n => n.row === 6))
  const melody = bar => bar.flatMap(s => s.notes.filter(n => n.row === 5).map(n => [s.step,n.note,n.units]))
  assert.deepEqual(melody(repeat), melody(head))
  assert.equal(repeat[2].answer_bar, 9)
  assert.match(explain(repeat[2], 5), /такта 9/)
  const lift = p.through(177)
  assert.equal(lift[2].notes.find(n => n.row === 6).note, 62)
  assert.equal(lift[2].figure & 4, 4)
  assert.equal(lanes(lift[2])[6], 'Долгий тон')
  assert.equal(lift[2].harmony & (4 | 16), 0)
  assert.equal(lift[2].bow, 0)
  assert.match(explain(lift[2], 6), /D3 на октаву/)
  assert.match(explain(lift[4], 5), /уступает/)
  assert.match(report('choice', p.history, lift[2], 6), /переносится на октаву/)
})

test('the other hand never loses its projected accent to a pluck in its register', () => {
  const lift = preview(282).through(141)
  assert.equal(lift[2].notes.find(n => n.row === 6)?.note, 63)
  assert(!lift.some(s => s.notes.some(n => n.row === 5 && n.note === 63)))
  assert.equal(lift[0].occupied_figure, 0)
})

test('the second jazz break loses the bass, then leaves a whole pickup to the piano', () => {
  const p = preview(5691)
  const labels = []
  for (const bar of [137, 143, 144]) {
    const row = p.through(bar)
    const s = row[0]
    assert.equal(s.bass, 0)
    labels.push(reading(outline(p.history, s))[0])
    if (bar === 143) {
      assert.equal(s.harmony | s.figure | s.drums, 0)
      assert.match(explain(row[12], 1), /затакту/)
    }
    if (bar === 144) {
      assert.equal(s.hats | s.drums | s.figure | s.backbeat, 0)
      assert.equal(s.harmony & 0xff, 0)
      assert(row.slice(8).some(n => n.notes.some(k => k.row === 5)))
    }
  }
  assert.deepEqual(labels, ['Уходит бас', 'Ответ ударных', 'Затакт клавиш'])
})

test('wind and piano carry one subject, the archive retains the two-bar entry beyond bar 128', () => {
  for (const [seed, file, patch] of [[5312, 'tenor-', 50], [4234, 'trumpet-', 51]]) {
    const p = preview(seed)
    const first = p.through(1)[0]
    assert.equal(first.ground, 3)
    const [, reply, climb, , , last] = first.movement
    let connected = 0
    for (let bar = reply.end + 17; bar <= reply.end + 24; bar++) {
      for (const s of p.through(bar)) {
        assert.equal(s.figure & s.harmony, 0)
        const wind = s.notes.find(n => n.row === 6)
        if (wind) {
          assert.equal(wind.instrument, patch)
          assert(s.layers.some(l => l.file?.startsWith(file)))
          if (s.wind_from) {
            connected++
            assert.match(explain(s, 6), /./)
            assert.match(report('choice', p.history, s, 6), /дыхание/)
          }
        }
      }
    }
    assert(connected > 3)
    assert(climb.end < last.end)
    const head = bar => p.through(bar).map(s => Math.max(0, ...s.notes.filter(n => n.row === 5).map(n => n.note)))
    for (const delta of [1, 2]) {
      const home = reply.end + delta, recall = last.end + delta
      const a = head(home), b = head(recall)
      assert.deepEqual(a, b)
      assert(a.some(Boolean))
      const original = around(p.history.freeze(), home).bars.get(home)
      assert(original[15].actual)
      for (const s of p.through(recall)) {
        if (b[s.step]) assert.equal(s.answer_bar, home)
        for (const note of s.notes) assert(names[note.instrument])
      }
    }
  }
})

test('the edge of a cymbal decays behind the stick and the pedal closes under the tenor', () => {
  const p = preview(5691)
  const hats = (bar, step) => bar[step].layers.filter((layer) => layer.row === 2)
  const leadIn = p.through(8)
  const brush = hats(leadIn, 6)
  const tip = hats(leadIn, 10)
  assert(Number.isInteger(leadIn[6].open))
  assert.equal(leadIn[6].open & (1 << 6), 0)
  assert.match(explain(leadIn[6], 2), /Удар по краю тарелки/)
  assert.match(explain(leadIn[10], 2), /закрытой педалью/)
  assert(leadIn[6].aperture > 0.24)
  assert.equal(brush.length, 2)
  const metal = brush.find((layer) => layer.file.startsWith('loose'))
  const air = brush.find((layer) => layer.file.startsWith('shaker-up'))
  assert(air.delay > metal.delay && air.level < metal.level && air.gate < metal.gate)
  assert.equal(tip.length, 1)
  assert.match(tip[0].file, /^pedal/)
  assert(tip[0].gate < metal.gate)
  const lift = hats(p.through(48), 2)
  const edge = lift.find((layer) => layer.file.startsWith('shaker-'))
  const stick = lift.find((layer) => layer.file.startsWith('open'))
  assert(edge.level < stick.level && edge.gate < stick.gate)
  const run = p.through(49)
  for (const step of [2, 6]) {
    const stroke = hats(run, step)
    assert.equal(stroke.length, 1)
    assert.match(stroke[0].file, /^pedal/)
    assert(stroke[0].gate > 0.01 && stroke[0].gate < 0.035)
  }
})

test('the signal view shows the exact PCM cue and remaining transposed duration', () => {
  const p = preview(5691)
  const step = p.through(9)[0]
  const pluck = step.layers.find((l) => l.row === 4 && l.file?.startsWith('upright-'))
  const file = readFileSync(new URL('../engine/bank/' + pluck.file, import.meta.url))
  const rate = file.readUInt32LE(24)
  const frames = (file.length - 44) / 2 - 4
  assert(pluck.read_from > 0.01)
  assert(Math.abs((pluck.read_from + pluck.available * pluck.rate) * rate - frames) < 0.02)
  assert.match(report('signal', p.history, step, 4), /Начало чтения WAV/)
  const kick = step.layers.find((l) => l.row === 0 && l.file)
  assert.equal(kick.read_from, 0)
})

test('the low lead in the echo track answers on beat four and resolves on beat one', () => {
  const p = preview(15014)
  for (const bar of [10, 12, 16, 18, 20, 26, 28, 32, 34, 36]) {
    const slots = p.through(bar)
    const lead = slots.filter(s => s.notes.some(n => n.row === 5))
    const pair = bar === 20 || bar === 36
    assert.deepEqual(lead.map(s => s.step), pair ? [12, 14] : [12], 'bar ' + bar)
    assert(lead[0].notes.some(n => n.row === 0) || bar < 25)
    const next = p.through(bar + 1)[0]
    for (const s of lead) {
      const n = s.notes.find(n => n.row === 5)
      assert.equal(n.units, pair ? 4 : 8)
      assert(s.elapsed + n.delay + n.seconds <= next.elapsed)
    }
    assert(next.notes.some(n => n.row === 4))
    assert(next.notes.some(n => n.row === 5))
  }
})

test('four and five distinct pitches share a chord attack without octave doubling', () => {
  for (const [seed, bar, at, tones] of [
    [15014, 1, 0, [48, 53, 62, 69]],
    [15014, 3, 8, [50, 55, 65, 70]],
    [10237, 25, 0, [55, 58, 62, 65, 72]],
    [5691, 1, 6, [46, 53, 62, 67, 72]],
    [782357, 9, 1, [48, 51, 55, 58]],
  ]) {
    const p = preview(seed)
    const row = p.through(bar)
    const slot = row[at]
    const fingers = slot.notes.filter(n => n.row === 7)
    const chord = slot.notes.filter(n => n.row >= 5)
    assert.equal(slot.comping, 1 << at)
    assert(chord.some(n => n.row !== 7 && n.note === slot.grip_lead))
    assert.deepEqual(chord.map(n => n.note).sort((a,b) => a-b), tones)
    assert.equal(new Set(tones.map(n => n % 12)).size, tones.length)
    assert(Math.max(...chord.map(n => n.delay)) - Math.min(...chord.map(n => n.delay)) < 0.004)
    assert(fingers.length > 0)
    for (const n of fingers) {
      const source = slot.layers.find(l => l.row === 7 && l.note === n.note)
      assert.match(source.file, /^ep-/)
      assert(source.gate <= source.available && source.gate === n.seconds)
      assert(slot.chord & (1 << (n.note % 12)))
    }
    assert.equal(lanes(slot)[7], seed === 10237 ? 'Гармония' : 'Аккорд')
    const view = report('choice', p.history, slot, 7)
    assert.match(view, /Вместе/)
    assert.doesNotMatch(view, /undefined|NaN|смычок/)
    if (seed === 15014 && bar === 3) {
      assert.deepEqual(holding(p.history, row[12], 7).map(n => n.note), [50, 65])
    }
  }
})
