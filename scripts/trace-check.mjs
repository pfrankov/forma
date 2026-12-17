// Repeatable audit of *forecast* choices against newly executed ones.
// No audio device and no input from a view or from the inspector's copy.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { offline, profile } from '../tests/offline.js'
import { Timeline, traceReader, atIndex, indexOf } from '../web/trace.js'

import {
  seeds,
  selection,
  seconds as pairLength,
  changeAt,
  transitionMeter,
} from './transition-cases.mjs'
const seed = 782357
const rate = 48000
const compiled = new WebAssembly.Module(
  readFileSync(
    new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
  ),
)
const decoder = traceReader(await WebAssembly.instantiate(compiled))
const route = [2, 1, 3, 0, 1, 2, 3, 1, 0]
// Two full rounds, then one complete 16-bar phrase of Pulse. A quiet
// entrance may have no syncopation before the next ten-second switch.
const changesInSet = 2 * route.length + 1
const interval = 4012
const switchDuration = Math.ceil(((changesInSet - 1) * interval + 200) * 128 / rate) + 37

function compare(a, b) {
  // Envelope parameters, timing and filter coefficients can move between
  // projection and onset. Compare the musical outcome and selected sources.
  for (const name of [
    'bar',
    'step',
    'mode',
    'root',
    'chord',
    'figure',
    'drums',
    'harmony',
    'bass',
    'owners',
    'events',
    'voices',
    'path_action',
    'path_draw',
    'path_last',
    'path_older',
    'path_before',
    'path_energy',
    'path_variety',
    'path_still',
    'path_late',
    'path_blocked',
    'path_place',
    'path_theme',
    'path_answer',
    'path_lift',
    'path_space',
    'path_return',
    'pedal',
    'held_a',
    'held_b',
    'held_c',
    'main_patch',
    'reply_patch',
    'entrance',
    'first_kick',
    'subject',
    'plan_a',
    'plan_b',
    'plan_c',
    'plan_d',
    'bass_from',
    'bass_damping',
    'house_feel',
    'breakdown',
    'intent',
    'legato_from',
    'ground',
    'ground_low',
    'ground_other',
    'figure_home',
    'joined_notes',
    'phrasing',
    'variation_at',
    'figure_delay',
    'figure_return',
    'figure_origin',
    'figure_pitch',
    'solo_patch',
    'answer_bar',
    'wind_from',
    'bow',
    'soften',
    'first_patch',
    'low_patch',
    'kick_note',
    'history',
    'record_id',
    'repeated_id',
    'kit',
    'tone',
    'sync_row',
    'sync_at',
    'sync_beat',
    'sync_next',
    'sync_shift',
    'bass_rule',
    'lead_rule',
    'open',
    'shaker',
    'hats',
    'backbeat',
    'skins',
    'skins_cell',
    'shaker_cell',
    'echo_accents',
    'bass_pickups',
    'keys_rest',
    'palm',
    'accent',
    'open_req',
    'rejected',
    'movement_at',
    'opening_level',
    'segment',
    'pressure',
    'edit',
    'home_bar',
    'answer_at',
    'omitted',
    'postponed_step',
    'postponed_pitch',
    'wait_from',
    'low_echo',
    'reply_kind',
    'line_pitch',
    'line_at',
    'line_motion',
    'line_prior',
    'backing_rule',
    'figure_free',
    'reply_from',
    'reply_target',
    'reply_key',
    'reply_low_at',
    'reply_low',
    'reply_next',
    'tie_step',
    'tie_from',
    'tie_pitch',
    'join_from',
    'join_pitch',
    'held_from',
    'held_to',
    'held_at',
    'arrival',
    'aperture',
    'bass_voice',
    'lead_voice',
    'reply_voice',
    'chord_voice',
    'kick_voice',
    'tie_a',
    'tie_b',
    'tie_c',
    'occupied_figure',
  ]) {
    assert.equal(a[name], b[name], a.bar + '.' + a.step + ' ' + name)
  }
  assert.equal(a.line_seconds > 0, b.line_seconds > 0)
  assert.equal(a.line_share > 0, b.line_share > 0)
  assert.equal(a.rejected, 0)
  assert(a.path_action >= 1 && a.path_action <= 5, 'missing direction at ' + a.bar + '.' + a.step)
  if (a.path_draw) {
    const weights = [a.path_theme, a.path_answer, a.path_lift, a.path_space, a.path_return]
    const lower = weights.slice(0, a.path_action - 1).reduce((n, i) => n + i, 0)
    assert(lower < a.path_draw && a.path_draw <= lower + weights[a.path_action - 1])
    if (a.path_late) assert(a.path_answer === 0)
    if (a.path_still) assert(a.path_lift === 0)
  }
  assert.deepEqual(a.movement, b.movement)
  assert.deepEqual(a.motifLine, b.motifLine)
  assert.deepEqual(a.road, b.road)
  assert.deepEqual(a.voicing, b.voicing)
  for (const name of ['shade', 'perspective', 'preroll'])
    assert(Math.abs(a[name] - b[name]) < 0.0002, name + ' at ' + a.bar + '.' + a.step)
  for (const n of a.notes) {
    if (a.mode !== 2) continue
    if (n.row === 0) assert.equal(n.placement, 0)
    assert(n.placement >= -a.preroll - 0.000001 && n.placement <= 0.010001)
    const layers = a.layers.filter((l) => l.row === n.row && l.note === n.note)
    assert(layers.length)
    assert.equal(n.delay, Math.min(...layers.map((l) => l.delay)))
    assert(n.delay + 1e-6 >= a.preroll + n.placement)
  }
  assert.deepEqual(a.choices, b.choices)
  function notes(slot) {
    return slot.notes.map((n) => [
      n.row,
      n.instrument,
      n.bus,
      n.note,
      n.units,
      n.art,
      n.across,
      n.voice,
      n.family,
    ])
  }
  function layers(slot) {
    return slot.layers.map((n) => [n.row, n.note, n.sounding, n.file, n.model, n.exciter_model, n.exciter_mix])
  }
  assert.deepEqual(notes(a), notes(b))
  assert.deepEqual(layers(a), layers(b))
}
function check(mode, seconds, pair = null, variation = seed) {
  const changing = mode === 'switch' || !!pair
  const tape = new Timeline(decoder)
  let steps = 0,
    pitches = 0,
    decisions = 0,
    maxTimeDifference = 0,
    maxDelayDifference = 0,
    maxGateDifference = 0,
    maxLineDifference = 0,
    syncs = 0,
    revisions = 0,
    changes = 0
  const meter = pair ? transitionMeter(rate) : null
  const { send, run, left, right } = offline({
    seed: variation,
    rate,
    mode: mode === 'switch' ? 0 : mode,
    report: (packet) => {
      if (packet.type !== 'trace') return
      const next = tape.head && atIndex(tape, indexOf(tape.head) + 1)
      const before = tape.head
      const actual = tape.accept(packet)
      if (packet.revision) {
        assert.equal(indexOf(before), indexOf(actual))
        revisions++
        return
      }
      if (packet.at >= 0) {
        assert(next && !next.actual && actual.actual)
        compare(actual, next)
        maxLineDifference = Math.max(maxLineDifference,
          Math.abs(actual.line_seconds - next.line_seconds),
          Math.abs(actual.line_share - next.line_share) * 240 / actual.bpm)
        for (const [i, n] of actual.notes.entries()) {
          const gate = Math.abs(n.seconds - next.notes[i].seconds)
          maxGateDifference = Math.max(maxGateDifference, gate)
          const delta = Math.abs(n.delay - next.notes[i].delay)
          if (!changing || actual.mode === 3) assert.equal(delta, 0)
          maxDelayDifference = Math.max(maxDelayDifference, delta)
        }
        if (actual.notes.some((n) => n.across)) syncs++
        steps++
        maxTimeDifference = Math.max(maxTimeDifference, Math.abs(actual.elapsed - next.elapsed))
      }
      pitches += actual.notes.filter((n) => n.note).length
      decisions += actual.choices.length
    },
  })
  send('trace', true)
  for (let frame = 0; frame < (seconds * rate) / 128; frame++) {
    if (pair && frame === (changeAt * rate) / 128) {
      send('params', profile(Number(pair[1])))
      changes++
    }
    if (mode === 'switch' && changes < changesInSet && frame % interval === 200)
      send('params', profile(route[changes++ % route.length]))
    run()
    meter?.add(left, right)
  }
  assert.equal(revisions, changes)
  if (mode === 'switch') assert.equal(changes, changesInSet)
  assert(maxTimeDifference < 0.001 && maxDelayDifference < 0.001)
  // Note-off is projected during a tempo glide. Keep the difference
  // within one audio callback, and a tenth of a millisecond at rest.
  assert(
    Math.max(maxGateDifference, maxLineDifference) < (changing ? 128 / rate : 0.0001),
    JSON.stringify({ mode, pair, variation, maxGateDifference, maxLineDifference }),
  )
  if (pair) assert.equal(changes, 1)
  else if (mode === 1) assert.equal(syncs, 0)
  else assert(syncs > 0, JSON.stringify({ mode, changes, variation, syncs }))
  return {
    ...(pair ? { pair, seed: variation, signal: meter.summary() } : {}),
    mode,
    seconds,
    changes,
    revisions,
    steps,
    pitches,
    decisions,
    maxTimeDifference,
    maxDelayDifference,
    maxGateDifference,
    maxLineDifference,
    syncs,
  }
}
const selected = selection(process.argv.slice(2))
const runs = selected
  ? selected.flatMap((pair) => seeds.map((n) => check(Number(pair[0]), pairLength, pair, n)))
  : [0, 1, 2, 3, 'switch'].map((mode, i) => check(mode, [144, 185, 410, 260, switchDuration][i]))
console.log(
  JSON.stringify(
    {
      rate,
      ...(selected ? { changeAt } : { seed }),
      runs,
      compared: runs.reduce((a, r) => a + r.steps, 0),
    },
    null,
    2,
  ),
)
