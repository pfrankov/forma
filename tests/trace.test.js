import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { offline, profile } from './offline.js'
import { Timeline, traceReader, indexOf, atIndex } from '../web/trace.js'
import {
  lane,
  explain,
  hit,
  origin,
  lanes,
  advanceReason,
  primaryRow,
  holding,
  duration,
} from '../web/decisions.js'
import { report, routing } from '../web/inspect-report.js'

const wasm = new WebAssembly.Module(
  readFileSync(
    new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
  ),
)
const reader = traceReader(await WebAssembly.instantiate(wasm))
const bank = JSON.parse(readFileSync(new URL('../engine/bank/sources.json', import.meta.url)))
const decision = (s) => [
  s.mode,
  s.root,
  s.chord,
  s.voicing.low,
  s.voicing.mid,
  s.voicing.high,
  s.bass,
  s.harmony,
  s.figure,
  s.drums,
  s.hats,
  s.backbeat,
  s.skins,
  s.shaker,
  s.shaker_cell,
  s.postponed_step,
  s.postponed_pitch,
  s.echo_accents,
  s.keys_rest,
  s.plan_a,
  s.plan_b,
  s.plan_c,
  s.plan_d,
  s.bass_from,
  s.join_from,
  s.join_pitch,
  s.tie_step,
  s.tie_from,
  s.tie_pitch,
  s.line_pitch,
  s.line_at,
  s.line_motion,
  s.line_prior,
  s.line_seconds > 0,
  s.line_share > 0,
  s.backing_rule,
  s.figure_free,
  s.reply_from,
  s.reply_target,
  s.reply_key,
  s.reply_low_at,
  s.reply_low,
  s.reply_next,
  s.bass_damping,
  s.return_touch,
  s.open,
  s.bass_pickups,
  s.palm,
  s.owners,
  s.sync_row,
  s.sync_at,
  s.sync_beat,
  s.sync_next,
  s.sync_shift,
  s.notes.map((n) => [n.row, n.instrument, n.note, n.units, n.art, n.across]),
  s.choices,
  s.layers.map((n) => [n.row, n.note, n.file, n.exciter_model, n.exciter_mix]),
]
const run = (n, blocks) => {
  for (let i = 0; i < blocks; i++) n.run()
}
function inspect(options, verify = () => {}) {
  const tape = new Timeline(reader)
  let messages = 0
  const stream = offline({
    ...options,
    report: (packet) => {
      if (packet.type !== 'trace') return
      const old = tape.head && atIndex(tape, indexOf(tape.head) + 1)
      const current = tape.accept(packet)
      verify(current, old, packet, tape)
      messages++
    },
  })
  return { tape, ...stream, packets: () => messages }
}

test('the live trace decodes the same PCM zones and ranks the actual notes, including rests', () => {
  const a = inspect({ mode: 2 })
  assert.equal(a.packets(), 0)
  a.send('trace', true)
  const v = a.tape,
    one = v.bars.get(1)
  assert.equal(one.length, 16)
  assert.equal(v.bars.get(2).length, 16)
  assert.equal(one[0].actual, 1)
  assert.equal(one[1].actual, 0)
  assert.equal(one[0].seed, 782357)
  assert.equal(one[0].channels.length, 9)
  assert.equal(one[1].channels, null)
  assert.equal(one[0].peaks, null)
  assert.equal(origin(v, one[3], 5), 'В плане')
  assert.equal(origin(v, one[7], 6), 'Прогноз')
  assert.equal(origin(v, v.bars.get(2)[3], 5), 'Прогноз')
  const two = v.bars.get(2)
  const { goal, previous, count, pitch, price, other, cost, third, cost3, weight, repeat } =
    one[9].choices[0]
  assert.deepEqual(
    [goal, previous, count, pitch, price, other, cost, third, cost3, weight, repeat],
    [51, 48, 10, 51, 3, 50, 7, 48, 31, 5, 16],
  )
  assert.equal(one[9].legato_from, 48)
  assert.match(explain(one[9], 5), /E♭3.*C3/)
  assert.match(report('choice', v, one[9], 5), /Легато · C3 → E♭3/)
  assert.match(report('form', v, one[9], 5), /Дуга/)
  assert.equal(one[0].figure, 0)
  assert.equal(one[0].reply_kind, 5)
  assert.equal(one[10].join_from, 10)
  assert.match(explain(one[10], 4), /E♭3.*10.*E♭2/)
  assert.equal(two[1].figure_cell & two[1].harmony, 0)
  assert(hit(two[1].harmony, 1))
  assert(!two[1].notes.some((n) => n.row === 6))
  assert.match(explain(two[1], 6), /клавиши/)
  assert(!two[0].notes.some((n) => n.row === 6))
  const answer = two[2]
  assert(hit(answer.figure_cell & answer.figure_free, 2))
  assert.deepEqual([answer.reply_from, answer.reply_target, answer.reply_low_at], [2, 3, 3])
  assert.deepEqual([answer.reply_key, answer.reply_low, answer.reply_next], [55, 36, 50])
  assert.equal(answer.notes.filter((n) => n.row === 6).length, 1)
  assert.equal(answer.choices.length, 1)
  const companion = answer.choices[0]
  assert.deepEqual([companion.kind, companion.original, companion.pitch], [15, 55, 51])
  assert.match(explain(answer, 6), /G3.*шага 2.*шаге 3.*E♭3.*Бас C2.*D3/)
  assert.match(report('choice', v, answer, 6), /раньше клавиш.*от терции до сексты/)
  assert.equal(one[9].layers[1].exciter_model, 8)
  assert(one[9].layers[1].exciter_mix > 0)
  assert.match(report('signal', v, one[9], 5), /Два слегка расстроенных голоса/)
  assert.deepEqual(
    one[9].layers.map((s) => s.file),
    ['tx-fm-52.wav', 'clarinet-56.wav'],
  )
  // The second organ register used to sound an octave above the FM key.
  for (const part of one[9].layers)
    assert(Math.abs(part.center + 12 * Math.log2(part.rate) - 51) < 0.06)
  assert(one[9].layers.every((s) => s.gate < s.available))
  const [colour, key] = one[9].layers
  assert(key.attack > 0 && key.attack <= 0.002)
  assert(colour.attack > 0.01 && colour.delay >= key.delay)
  for (const s of one)
    for (const layer of s.layers) assert.equal(layer.file, bank[layer.index].file)
  assert.deepEqual(
    one[2].layers.filter((n) => n.row === 4).map((n) => n.file),
    ['low-8-36.wav'],
  )
  assert.deepEqual(
    answer.layers.filter((n) => n.row === 6).map((n) => n.file),
    ['tx-fm-52.wav'],
  )
  assert.match(report('signal', v, one[9], 5), /коэффициенты|появятся при исполнении/)
  const frozen = v.freeze()
  const bytes = JSON.stringify([...frozen.bars])
  run(a, 9000)
  assert.equal(v.bars.size, 9)
  assert.deepEqual(JSON.stringify([...frozen.bars]), bytes)
  assert.equal(frozen.bars.get(1)[3].actual, 0)
  assert(v.head.bar > 10)
  a.send('trace', false)
  const n = a.packets()
  run(a, 1560)
  assert.equal(a.packets(), n)
  a.send('trace', true)
  assert(v.bars.get(v.head.bar - 1).every((s) => s.actual))
})

test('the conductor explains fixed phrases, repeat costs and shared decisions at a handoff', () => {
  const a = inspect({ mode: 2 })
  a.send('trace', true)
  const v = a.tape
  let s = v.bars.get(1)[0]
  // A phrase belongs to the groove. Keyboard notes must not move
  // the seat forward, or erase the kit's short stereo return.
  assert(s.channels[3].distance > 0.32)
  assert(s.channels[1].drum_room > 0 && s.channels[1].delay === 0)
  assert(s.channels.every((ch, i) => i === 1 || ch.drum_room === 0))
  assert.match(report('signal', v, s, 0), /Короткая комната ударных/)
  assert.deepEqual([s.path_action, s.path_draw, s.path_place], [1, 0, 1])
  assert.match(report('choice', v, s, 0), /На этой границе выбор закреплён/)
  assert.match(report('choice', v, s, 0), /G1/)
  run(a, 375 * 8)
  const quiet = v.bars.get(4)
  assert(quiet.every((slot) => slot.keys_rest && !slot.harmony && !slot.figure))
  assert.match(explain(quiet[0], 5), /целый такт басу и ударным/)
  assert(quiet.every((slot) => slot.bass && slot.drums === 0x1111))
  const pickup = quiet.find((s) => hit(s.bass_pickups, s.step))
  assert(pickup.notes.some((n) => n.row === 4))
  assert.match(explain(pickup, 4), /тихий подхват/)
  const tap = quiet.find((s) => s.palm)
  assert(hit(tap.skins, tap.step))
  assert.match(explain(tap, 3), /Ладонь/)
  s = v.bars.get(5)[0]
  assert.deepEqual(
    [s.path_action, s.path_place, s.path_last, s.path_before, s.path_theme, s.path_draw],
    [1, 2, 1, 9, 3, 3],
  )
  const tree = report('form', v, s, 0)
  assert.match(tree, /с 9 до 3/)
  assert.match(tree, /3 из 47/)
  assert.match(tree, /Импульс Unitra/)
  assert.match(tree, /Короткий бас Unitra/)
  assert.equal((tree.match(/class="path-row"/g) || []).length, 5)
  assert.equal(s.main_patch, 27)
  assert.equal(s.reply_patch, 28)
  assert.equal(s.kit, 3)
  run(a, 375 * 71)
  const junction = v.bars.get(41)[0]
  assert.equal(junction.overlap, 9)
  assert.equal(junction.path_place, 6)
  assert.equal(junction.path_draw, 0)
  assert.equal(junction.path_action, 4)
  assert.equal(junction.deck_low, 0)
  assert.equal(junction.deck_high, 1)
  assert.equal(junction.record_id, 2)
  assert.equal(junction.main_patch, 37)
  assert.match(report('form', v, junction, 5), /Широкий синтезаторный аккорд/)
  assert.match(report('form', v, junction, 5), /клавиши переходят/)
})

test('a picked octave releases the string and leaves the low register under its root', () => {
  const a = inspect({ mode: 2, seed: 788357 })
  a.send('trace', true)
  const bar = a.tape.bars.get(1)
  const forces = []
  for (const [step, pitch] of [
    [6, 36],
    [11, 48],
  ]) {
    const hand = bar[step]
    const note = hand.notes.find((n) => n.row === 4)
    assert.deepEqual([note.instrument, note.note], [35, pitch])
    const layers = hand.layers.filter((n) => n.row === 4)
    assert.equal(layers.length, 2)
    const body = layers.find((n) => n.model === 3)
    const pluck = layers.find((n) => n.model === 0)
    assert(pluck.relax > 0 && pluck.level < 1.3 * note.level)
    assert.equal(pluck.note, body.note)
    assert.equal(pluck.gate, body.gate)
    assert.equal(pluck.delay, body.delay)
    forces.push(body.level / note.level)
  }
  assert(forces[0] > forces[1] && forces[1] > 0)
})

test('late sleep explains intersecting rules without offering a forbidden answer or crest', () => {
  const a = inspect({ mode: 1 })
  a.send('trace', true)
  const s = a.tape.bars.get(1)[0]
  const late = {
    ...s,
    path_action: 5,
    path_place: 5,
    path_still: 1,
    path_late: 1,
    path_draw: 7,
    path_last: 4,
    path_older: 2,
    path_before: 24,
    path_blocked: 8,
    path_theme: 0,
    path_lift: 0,
    path_answer: 0,
    path_space: 0,
    path_return: 20,
  }
  const result = report('form', a.tape, late, 0)
  assert.match(result, /исключены подъём и ответ/)
  assert.match(result, /Осталась одна ветка «Возврат»/)
  assert.match(result, /тема исключена/)
  assert.match(result, /«Разрежение» исключена/)
  assert.doesNotMatch(result, /доступны ответ|к ответу и подъёму/)
  const early = report(
    'form',
    a.tape,
    { ...late, path_answer: 8, path_late: 0, path_draw: 12 },
    0,
  )
  assert.doesNotMatch(early, /Осталась одна ветка|поздней части сна/)
  assert.match(early, /Во сне подъём исключён/)
})

test('the last Deep response rings across a rhythm bar and releases on the next chord', () => {
  const a = inspect({ mode: 2, seed: 1846604600 })
  run(a, 45 * 375)
  a.send('trace', true)
  const answer = a.tape.bars.get(23)[0]
  assert.equal(answer.actual, 0)
  assert.equal(answer.channels, null)
  run(a, 7 * 375)
  const played = a.tape.bars.get(23)[0]
  const space = a.tape.bars.get(24)[4]
  const back = a.tape.bars.get(25)[7]
  assert.equal(played.echo, answer.echo)
  assert.equal(played.harmony, 1)
  assert.equal(space.harmony, 0)
  assert.equal(space.echo, played.echo)
  assert(played.echo > 6.8 && played.echo <= 7.2, String(played.echo))
  assert(back.echo < 2)
  assert(space.channels[3].delay > 3 * back.channels[3].delay)
})

test('a change revises the next step before the downbeat without counting an extra note', () => {
  let changes = 0,
    updates = 0,
    checked = 0,
    worst = 0
  const a = inspect({ mode: 1 }, (s, prev, pkt, v) => {
    if (pkt.revision) {
      updates++
      assert.equal(indexOf(prev), indexOf(s) + 1)
      const n = atIndex(v, indexOf(s) + 1)
      assert.equal(n.target, 2)
      assert(!n.actual && !n.peaks && !n.channels)
    } else if (pkt.at >= 0) {
      checked++
      assert.deepEqual(decision(s), decision(prev))
      worst = Math.max(worst, Math.abs(prev.elapsed - s.elapsed))
    }
  })
  a.send('trace', true)
  run(a, 32)
  const old = a.tape.freeze()
  const info = JSON.stringify([...old.bars])
  for (let k = 0; k < 150; k++) {
    const adjusted = profile(2)
    adjusted[1] = 125 + (k % 2)
    a.send('params', adjusted)
    changes++
    a.run()
  }
  run(a, 375 * 6)
  assert.equal(JSON.stringify([...old.bars]), info)
  assert(updates > 0 && updates <= 8 && changes === 150 && checked > 20)
  assert(worst < 0.001, 'largest timestamp error ' + worst)
})

test('individual commands agree with the scheduler on four scores and a deck handoff', () => {
  const cases = new Set()
  let total = 0,
    measured = 0
  for (const mode of [0, 1, 2, 3]) {
    let block = -1
    const a = inspect({ mode }, (s, prev, pkt, v) => {
      if (prev) {
        assert.deepEqual(decision(prev), decision(s))
        // Forecasts integrate the tempo glide. Check durations against
        // the same 0.1 ms budget as note-off, not bitwise f32 equality.
        assert(Math.abs(s.line_seconds - prev.line_seconds) < 0.0001)
        assert(Math.abs(s.line_share - prev.line_share) * 240 / s.bpm < 0.0001)
      }
      if (pkt.at >= 0) {
        assert.equal(pkt.at, (block * 128 + s.offset) / pkt.rate)
        assert(Math.abs(s.elapsed - pkt.at) < 0.0001)
      }
      assert.equal(s.rejected, 0)
      for (const choice of s.choices) {
        assert(s.notes.some((n) => n.row === choice.row && n.note === choice.pitch))
        assert(choice.price <= choice.cost || !choice.other)
        assert(choice.cost <= choice.cost3 || !choice.third)
        assert(hit(s.chord, choice.pitch % 12))
        if (choice.blocks) assert(choice.excluded !== choice.pitch)
        if (choice.kind === 13 || choice.kind === 14) {
          assert(choice.price >= choice.remaining)
          const detail = report('choice', v, s, choice.row)
          assert.match(detail, /Оценка продолжения/)
        }
        if (choice.kind === 15) {
          assert.equal(choice.row, 6)
          assert.equal(s.step + 1, s.reply_target)
          const here = v.bars.get(s.bar)
          const key = here[s.reply_from - 1].notes.find((n) => n.row === 5 && n.note === s.reply_key)
          assert(key && key.note > choice.pitch)
          if (s.reply_low_at)
            assert.equal(here[s.reply_low_at - 1].notes.find((n) => n.row === 4).note, s.reply_low)
          else {
            assert.equal(s.mode, 0)
            assert.equal(s.reply_low, s.pedal)
          }
          assert(holding(v, s, 5).some((n) => n.note === key.note))
        }
        if (choice.borrowed && [13, 14, 16].includes(choice.kind)) {
          assert.equal(s.mode, 2)
          const bar =
            s.bar - s.movement_at + s.home_bar - 1 + Math.floor((choice.borrowed - 1) / 16)
          const step = (choice.borrowed - 1) % 16
          const heard = v.bars.get(bar)?.[step]
          if (heard)
            assert(
              heard.notes.some((n) => n.row === 5 && n.note === choice.original),
            )
          assert.match(
            explain(s, choice.row),
            new RegExp('из такта ' + bar + ', шаг ' + (step + 1)),
          )
        }
        cases.add(choice.kind)
      }
      const phrase = v.bars.get(s.bar)[0].road
      if (!s.overlap) {
        assert(phrase.length === 4 || phrase.length === 8)
        const target = phrase[Math.floor(s.phrase / phrase[0].span)]
        assert.equal(target.root, s.root)
        assert.equal(target.chord, s.chord)
      } else assert.equal(phrase.length, 0)
      if (s.peaks) {
        assert(s.peak_frames > 0 && s.peaks.length === 13)
        for (const pair of s.peaks) assert(pair.every((n) => Number.isFinite(n) && n >= 0))
        if (s.peaks[12][0] !== s.peaks[12][1]) measured++
      }
      if (mode === 2) {
        for (const [row, mask] of [
          s.drums,
          s.backbeat,
          s.hats,
          s.shaker | s.skins,
          s.bass,
          s.harmony,
          s.figure,
        ].entries()) {
          assert.equal(
            s.notes.some((n) => n.row === row),
            hit(mask, s.step),
          )
        }
        if (s.overlap) {
          for (const [i, at] of [s.bass_at, s.harmony_at, s.figure_at].entries())
            assert.equal(hit(s.owners, i), s.overlap > at)
        }
      }
      const ids = lanes(s)
        .map((_, i) => (lane(s, i) ? i : null))
        .filter((i) => i !== null)
      for (const row of ids) {
        const reason = explain(s, row)
        assert(reason && !/undefined|NaN/.test(reason))
        if (s.step === 0 || s.notes.some((n) => n.row === row)) {
          const all =
            ['choice', 'form', 'signal'].map((t) => report(t, v, s, row)).join('') +
            routing(v, s, row)
          assert.doesNotMatch(all, /undefined|NaN| style="/)
        }
      }
      if (s.step === 0) assert(advanceReason(s, v.bars.get(s.bar + 1)[0]))
      total++
    })
    a.send('trace', true)
    const bytes = a.node.dsp.memory.buffer.byteLength
    for (block = 0; block < 375 * [74, 84, 115, 75][mode]; block++) a.run()
    assert.equal(a.node.dsp.memory.buffer.byteLength, bytes)
  }
  assert(total > 1400)
  assert(measured > 1000)
  for (const rule of [1, 3, 6, 7, 8, 13, 14, 15, 16]) assert(cases.has(rule), String([...cases]))
})

test('the inspector survives mode changes and reseeding with bit-identical stereo', () => {
  let number = 0,
    bridge = 0
  const a = inspect({ seed: 0xfabe3500, mode: 2 }, (s, prev) => {
    if (number === 0) assert.equal(s.seed, 0xfabe3500)
    number++
    if (s.bridge_1) {
      bridge++
      assert(s.bridge_at <= s.elapsed && s.bridge_2 > 0)
    }
    assert(Number.isFinite(s.elapsed))
  })
  const control = offline({ seed: 0xfabe3500, mode: 2 })
  for (let k = 0; k < 375 * 27; k++) {
    if (k % 1456 === 0) a.send('trace', true)
    if (k % 1456 === 1201) a.send('trace', false)
    for (const stream of [a, control]) {
      if (k === 610) stream.send('params', profile(3))
      if (k === 2035) stream.send('vary', 0xade123fe)
      if (k === 3640) stream.send('params', profile(0))
      if (k === 6624) stream.send('params', profile(2))
      stream.run()
    }
    assert.deepEqual(a.left, control.left)
    assert.deepEqual(a.right, control.right)
  }
  assert(number > 52)
  assert(bridge > 0)
})

test('previous-step stereo meters match the actual rendered frames, and never consume a partial step', () => {
  const a = inspect({ mode: 2 })
  run(a, 14)
  a.send('trace', true)
  const peak = [0, 0]
  let step = a.tape.head.step,
    frames = 0,
    complete = false,
    count = 0
  for (let i = 0; i < 1250; i++) {
    a.run()
    const head = a.tape.head
    const output = a.node.output
    for (let j = 0; j < 128; j++) {
      if (step !== head.step && j === head.offset) {
        if (complete) {
          assert.deepEqual(head.peaks[12], peak)
          assert.equal(frames, head.peak_frames)
          count++
        } else assert.equal(head.peaks, null)
        frames = 0
        peak.fill(0)
        step = head.step
        complete = true
      }
      for (let side = 0; side < 2; side++)
        peak[side] = Math.max(peak[side], Math.abs(output[side * 128 + j]))
      frames++
    }
  }
  assert(count > 20)
})

test('note values, performed lengths, the held beat and the two sides of a syncopation', () => {
  const a = inspect({ mode: 2 })
  a.send('trace', true)
  const v = a.tape
  const one = v.bars.get(1),
    two = v.bars.get(2)
  const first = one[1].notes.find((n) => n.row === 5)
  assert.deepEqual([first.note, first.units, Math.round(first.seconds * 1000)], [48, 16, 935])
  assert.match(report('choice', v, one[1], 5), /1\/2/)
  assert.match(report('choice', v, one[9], 5), /на 3 полутона вверх/)
  const shared = report('choice', v, two[2], 6)
  assert.equal((shared.match(/class="note-rule"/g) || []).length, 1)
  assert.match(shared, /3\/8.*679 мс/)
  assert.deepEqual(holding(v, two[4], 6).map((n) => n.note), [51])
  assert.deepEqual(holding(v, two[1], 6), [])
  assert.deepEqual(holding(v, two[8], 6), [])
  assert.deepEqual(holding(v, two[8], 5).map((n) => n.note), [55])
  const house = inspect({ mode: 2, seed: 89581 })
  house.send('trace', true)
  const chord = house.tape.bars.get(1)[0]
  // Less swing moves the eighth step closer to the straight grid.
  // Each finger still releases before its repeated pitch.
  const answer = house.tape.bars.get(1)[7]
  assert(Math.abs(answer.elapsed + answer.preroll - chord.elapsed - 7 * 15 / chord.bpm) < 0.006)
  for (const n of chord.notes.filter((note) => note.row === 5)) {
    const next = answer.notes.find((v) => v.row === 5 && v.note === n.note)
    assert(chord.elapsed + n.delay + n.seconds < answer.elapsed + next.delay)
  }
  assert.match(report('choice', house.tape, chord, 5), /7\/16.*781–791 мс/)
  assert.deepEqual(holding(house.tape, house.tape.bars.get(1)[1], 5).map((n) => n.note), [50, 59, 64])
  // Revisit the opening C across the third beat in the response.
  run(a, 375 * 24)
  const bar = v.bars.get(14),
    onset = bar[6],
    landing = bar[8]
  const note = onset.notes.find((n) => n.row === 5)
  assert.equal(note.note, first.note)
  assert.deepEqual([note.note, note.units, note.art, note.across], [48, 8, 4, 9])
  assert.equal(Math.round(note.seconds * 1000), 433)
  assert.deepEqual([onset.sync_at, onset.sync_beat, onset.sync_next], [7, 9, 13])
  assert.equal(primaryRow(onset), 5)
  assert.equal(primaryRow(onset, 2), 2)
  assert.deepEqual(
    landing.notes.map((n) => n.row),
    [0, 6],
  )
  assert.equal(holding(v, landing, 5)[0].from, indexOf(onset))
  assert.equal(holding(v, bar[10], 5).length, 0)
  const start = report('choice', v, onset, 5)
  const held = report('choice', v, landing, 5)
  assert.match(start, /Синкопа/)
  assert.match(start, /1\/4.*433 мс/)
  assert.match(start, /за 1\/8 до третьей доли/)
  // The answering phrase now keeps a fifth. The tie moved one
  // gesture earlier; retain both the positive and negative checks.
  const rank = onset.choices.find((r) => r.row === 5)
  assert.deepEqual([rank.previous, rank.interval, rank.price, rank.cost], [55, -7, 0, 21])
  assert.match(start, /От G3 к C3.*вниз/)
  assert.doesNotMatch(start, /При равном результате/)
  const tie = v.bars.get(13)[13]
  const equal = tie.choices.find((r) => r.row === 5)
  assert.deepEqual([equal.pitch, equal.other, equal.price, equal.cost], [56, 60, 14, 14])
  assert.match(report('choice', v, tie, 5), /При равном результате/)
  assert.match(start, /К доле · шаг 9/)
  assert.match(held, /К началу · шаг 7/)
  assert.doesNotMatch(held, /здесь нет новой ноты|пауза/i)
  assert(onset.layers.filter((l) => l.row === 5).every((f) => f.available > f.gate))
  assert.match(report('signal', v, onset, 5), /Доступно в записи/)
  assert.deepEqual([1, 2, 3, 4, 6, 8, 12, 16, 24, 32].map(duration), [
    '1/32',
    '1/16',
    '3/32',
    '1/8',
    '3/16',
    '1/4',
    '3/8',
    '1/2',
    '3/4',
    '1/1',
  ])
})

test('quiet and cinematic melodies keep the scored gate separate from decay', () => {
  for (const [mode, bar, at, units, across] of [
    [0, 5, 3, 8, 5],
    [3, 6, 12, 16, 13],
    [1, 9, 10, 24, 0],
  ]) {
    const a = inspect({ mode })
    a.send('trace', true)
    const v = a.tape
    for (let i = 0; i < 375 * 52 && !v.bars.has(bar); i++) a.run()
    const slots = v.bars.get(bar)
    const s = slots[at - 1]
    const n = s.notes.find((n) => n.row === 5)
    assert.deepEqual([n.units, n.across], [units, across])
    if (mode === 3) {
      const path = s.choices.find((r) => r.row === 5)
      assert(hit(path.hold, n.note % 12))
      assert.match(explain(s, 5), /оба аккорда/)
      assert.match(report('choice', v, s, 5), /Общие ноты/)
    }
    if (across) {
      assert(n.seconds > ((across - at) * 15) / s.bpm)
      assert(holding(v, slots[across - 1], 5).some((t) => t.note === n.note))
    } else assert(!slots.some((q) => q.sync_at))
    const signal = report('signal', v, s, 5)
    assert.match(signal, /Удержание/)
    if (mode < 2) {
      assert(n.fall > 0 && n.fall !== n.seconds)
      assert.match(signal, /Время спада/)
      const pedal = v.bars.get(1)[0]
      assert.match(report('signal', v, pedal, 4), /Отпускание/)
      assert.doesNotMatch(report('signal', v, pedal, 4), /Удержание/)
    }
  }
})

test('a rendered gesture and its answer carry the same player and explain the exit', () => {
  const a = inspect({ mode: 2, seed: 601896714 })
  a.send('trace', true)
  const start = a.tape.bars.get(1)[10]
  const voice = start.notes.find((n) => n.row === 5)
  assert.equal(voice.voice, start.lead_voice)
  assert.notEqual(voice.voice, start.reply_voice)
  const source = start.layers.find((n) => n.row === 5)
  assert.equal(source.sounding, voice.note)
  assert(source.pickup_hz > 0 && source.pickup_gain !== 0)
  const path = report('signal', a.tape, start, 5)
  assert.match(path, /Тембр · /)
  assert.match(path, /Резонанс язычка/)
  run(a, 375 * 34)
  const answer = a.tape.bars.get(17)[10]
  assert.equal(answer.choices.find((r) => r.row === 5).kind, 12)
  assert.match(explain(answer, 5), /обратную сторону/)
  run(a, 375 * 19)
  const ret = a.tape.bars.get(26)[3]
  assert.equal(ret.lead_voice, start.lead_voice)
  const r = ret.choices.find((k) => k.kind === 11)
  assert.equal(r.original, 65)
  assert.equal(r.pitch, 62)
  assert.equal(r.interval, -2)
  assert.match(explain(ret, 5), /такт 2\)/)
  assert.match(report('choice', a.tape, ret, 5), /Опора на выходе/)
})
test('the detuned synth and its string layer carry a shared pitch in the same register', () => {
  let tied = 0
  const a = inspect({ mode: 3 }, (s, old, packet, view) => {
    if (!s || !s.actual || s.step !== 0) return
    const carried = [s.tie_a, s.tie_b, s.tie_c].filter(Boolean)
    for (const pitch of carried) {
      assert(!s.notes.some((n) => n.row === 7 && n.note === pitch))
      assert(holding(view, s, 7).some((n) => n.note === pitch))
      tied++
    }
  })
  a.send('trace', true)
  run(a, 375 * 22)
  assert(tied > 0)
})
