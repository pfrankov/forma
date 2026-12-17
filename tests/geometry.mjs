// Inspect the actual WebGL commands issued by the local or published player.
// The proof view must expose the control points of the same strokes. No media
// playback, audio context or image source is needed for these checks.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { fileURLToPath } from 'node:url'
import { chromium, webkit } from 'playwright'
import { offline } from './offline.js'

function observe() {
  window.AudioContext = window.webkitAudioContext = class {
    constructor() { throw Error('No device output') }
  }
  HTMLMediaElement.prototype.play = () => { throw Error('No media output') }
  const api = WebGL2RenderingContext.prototype
  const stats = window.geometry = { frames: [], storage: [], textures: 0, uploads: 0, other: 0 }
  const watch = (name, sample) => {
    const call = api[name]
    api[name] = function (...args) {
      sample(this, args)
      return call.apply(this, args)
    }
  }
  const target = gl => gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING)
  function accumulating(gl) {
    return target(gl) && gl.isEnabled(gl.BLEND) && !gl.isEnabled(gl.DEPTH_TEST) &&
      gl.getParameter(gl.BLEND_SRC_RGB) === gl.ONE && gl.getParameter(gl.BLEND_DST_RGB) === gl.ONE
  }
  watch('clear', (gl, [mask]) => {
    if (!target(gl) || mask !== gl.COLOR_BUFFER_BIT ||
        gl.getParameter(gl.DEPTH_BITS) || gl.getParameter(gl.SAMPLES)) stats.other++
    stats.frames.at(-1).push('clear')
  })
  watch('drawArraysInstanced', (gl, [mode, first, count, instances]) => {
    const primitive = mode === gl.LINE_STRIP ? 'lines' : mode === gl.POINTS ? 'points' :
      mode === gl.TRIANGLE_STRIP ? 'strands' : 'unexpected'
    if (first || !accumulating(gl) || target(gl) !== window.resolved) stats.other++
    stats.frames.at(-1).push([primitive, instances, count, gl.isEnabled(gl.SCISSOR_TEST)])
  })
  watch('generateMipmap', () => stats.frames.at(-1).push('mipmaps'))
  watch('drawArrays', (gl, [mode, first, count]) => {
    const [, , w, h] = gl.getParameter(gl.VIEWPORT)
    if (mode === gl.POINTS) {
      if (!accumulating(gl) || first || !count || gl.isEnabled(gl.SCISSOR_TEST)) stats.other++
      const full = w === gl.drawingBufferWidth && h === gl.drawingBufferHeight
      if (full) window.resolved = target(gl)
      else {
        if (w !== Math.round(gl.drawingBufferWidth / 4) || h !== Math.round(gl.drawingBufferHeight / 4))
          stats.other++
        window.shadowGrid = target(gl)
      }
      return stats.frames.at(-1).push([full ? 'scatter' : 'density', count])
    }
    if (mode !== gl.TRIANGLES || first || count !== 3 || gl.isEnabled(gl.BLEND)) stats.other++
    if (!target(gl)) {
      window.filterProgram = gl.getParameter(gl.CURRENT_PROGRAM)
      return stats.frames.at(-1).push('filter')
    }
    if (w === 1 && h === 1) {
      window.lensGrid = target(gl)
      return stats.frames.at(-1).push('camera')
    }
    // One invocation supplies positions, light and the unexcited pose.
    if (gl.getParameter(gl.DRAW_BUFFER1) !== gl.COLOR_ATTACHMENT1 ||
        gl.getParameter(gl.DRAW_BUFFER2) !== gl.COLOR_ATTACHMENT2) stats.other++
    window.positionGrid = target(gl)
    stats.frames.push([['positions', w, h]])
  })
  watch('createTexture', () => stats.textures++)
  watch('texStorage2D', (gl, [type, levels, format, w, h]) => {
    if (type !== gl.TEXTURE_2D || ![gl.RGBA32F, gl.RG32F, gl.RGBA16F].includes(format)) stats.other++
    if (levels > 1 && (format !== gl.RGBA16F || levels < 7 ||
      w !== gl.drawingBufferWidth || h !== gl.drawingBufferHeight)) stats.other++
    stats.storage.push([w, h, format === gl.RGBA16F ? 'rgba16' : format === gl.RG32F ? 'rg32' : 'rgba32', levels])
  })
  // A direct additive light buffer needs no multisample resolve.
  for (const name of ['blitFramebuffer', 'renderbufferStorageMultisample', 'drawElements',
    'drawElementsInstanced', 'drawRangeElements', 'beginTransformFeedback'])
    watch(name, () => stats.other++)
  for (const name of ['texImage2D', 'texImage3D', 'texStorage3D', 'texSubImage2D', 'texSubImage3D',
    'compressedTexImage2D', 'compressedTexImage3D', 'compressedTexSubImage2D', 'compressedTexSubImage3D',
    'copyTexImage2D', 'copyTexSubImage2D', 'copyTexSubImage3D', 'bufferData', 'bufferSubData'])
    watch(name, () => stats.uploads++)
}

// Hold notes and lighting constant. A crossfade cannot light a pixel
// that is dark in both endpoint images. Check the production shader in
// all six pairings, independently of the player's transition clock.
async function morphs() {
  const revision = document.querySelector('meta[name=forma-revision]')?.content
  const load = file => import(new URL(file + (revision ? '?v=' + revision : ''), location.href).href)
  const { studio } = await load('studio.js')
  const { character, ending, pathLength, reflections, sheen, chordLight, glints, wake } = await load('curve.js')
  const { channels } = await load('motion.js')
  const canvas = document.createElement('canvas')
  const w = canvas.width = 448, h = canvas.height = 267
  const gl = canvas.getContext('webgl2', { antialias: false, depth: false })
  const render = studio(gl)
  const paths = Array.from({ length: 4 }, () => new Float32Array(pathLength))
  const state = new Float32Array(channels)
  function draw(from, to, t, level = 2) {
    const mix = new Float32Array(4)
    mix[from] = 1 - t
    mix[to] += t
    if (!render(mix, state, paths, level)) throw Error('Failed drawing level ' + level)
  }
  function lens(from, to, t) {
    draw(from, to, t)
    const camera = new Float32Array(4)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, window.lensGrid)
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.FLOAT, camera)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
    return camera
  }
  function sample(from, to, t, level = 2) {
    draw(from, to, t, level)
    const pixels = new Uint8Array(w * h * 4)
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    const value = new Uint8Array(w * h)
    for (let i = 0; i < value.length; i++)
      value[i] = Math.max(pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2])
    const passes = window.geometry.frames.at(-1)
    for (const name of ['positions', 'density', 'scatter', 'strands']) {
      if (passes.filter(call => call[0] === name).length !== 1)
        throw Error('Unexpected passes during a morph: ' + JSON.stringify({ from, to, t, passes }))
    }
    const [, columns, rows] = passes[0]
    const positions = new Float32Array(columns * rows * 4)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, window.positionGrid)
    gl.readPixels(0, 0, columns, rows, gl.RGBA, gl.FLOAT, positions)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
    if (!positions.every(Number.isFinite)) throw Error('Invalid surface coordinates')
    return { value, positions }
  }
  function distance(a, b) {
    let squared = 0
    for (let i = 0; i < a.length; i += 4) {
      for (let axis = 0; axis < 3; axis++) squared += (a[i + axis] - b[i + axis]) ** 2
    }
    return Math.sqrt(squared * 4 / a.length)
  }
  // Translate the frozen surface by one pixel in eight equal steps.
  // Compare temporal curvature with the spatial detail being moved.
  // Dimming the scene alone cannot bring down the ratio.
  function checkThreads(mode, minContrast, maxJitter) {
    const mix = new Float32Array(4)
    mix[mode] = 1
    const frame = new Float32Array([0.5, 0.5, 1, 1])
    const pixels = new Uint8Array(w * h * 4)
    let total = 0, edges = 0, detail = 0, flicker = 0
    let previous, older
    for (let step = 0; step <= 8; step++) {
      frame[0] = 0.5 + step / (8 * w)
      render(mix, state, paths, 2, frame)
      gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
      const values = new Uint16Array(w * h)
      for (let i = 0; i < values.length; i++) {
        const j = i * 4
        const y = pixels[j] + 2 * pixels[j + 1] + pixels[j + 2]
        values[i] = y
        total += y
        if (i % w && i >= w) {
          edges += Math.abs(y - values[i - 1]) + Math.abs(y - values[i - w])
          detail += (y - values[i - 1]) ** 2
        }
        if (older) flicker += (y - 2 * previous[i] + older[i]) ** 2
      }
      older = previous
      previous = values
    }
    const contrast = edges / total, jitter = flicker / detail
    if (!(contrast > minContrast && jitter < maxJitter))
      throw Error('Thread contrast or flicker ' + JSON.stringify({ mode, contrast, jitter }))
  }
  checkThreads(0, 0.23, 0.1)
  checkThreads(1, 0.23, 0.1)
  checkThreads(2, 0.23, 0.1)
  checkThreads(3, 0.32, 0.061)
  const endpoints = paths.map((_, i) => sample(i, i, 0))
  // Hold size and playback fixed, and change only the work per pixel.
  // The coarse light distribution must survive both a cut and recovery.
  const allocations = window.geometry.textures
  function distribution(pixels) {
    const bins = new Float64Array(20 * 12)
    for (let i = 0; i < pixels.length; i++) {
      const row = Math.floor(Math.floor(i / w) * 12 / h)
      bins[20 * row + Math.floor((i % w) * 20 / w)] += pixels[i]
    }
    return bins
  }
  for (let mode = 0; mode < 4; mode++) {
    let previous = endpoints[mode]
    for (const level of [1, 0, 1, 2]) {
      const here = sample(mode, mode, 0, level)
      if (distance(here.positions, previous.positions) !== 0) throw Error('Changed geometry with detail')
      const a = distribution(previous.value), b = distribution(here.value)
      const light = a.reduce((s, v) => s + v, 0)
      const delta = b.reduce((s, v, k) => s + Math.abs(v - a[k]), 0) / light
      if (!(delta < .065)) throw Error('Detail change moved the light ' + JSON.stringify({ mode, level, delta }))
      previous = here
    }
    if (previous.value.some((x, i) => x !== endpoints[mode].value[i])) throw Error('Detail drift')
  }
  if (window.geometry.textures !== allocations) throw Error('Reallocated unchanged targets')
  // Inject a crest first near the start and then towards the far end
  // of a single bundle. Its motion must not move the other voices or
  // change the camera framing, even if this is the outermost strand.
  const fixed = lens(3, 3, 0)
  for (let part = 0; part < 4; part++) {
    const origin = endpoints[3].positions
    const centres = []
    for (const section of [2, 8]) {
      const channel = wake + 4 * section + part
      state[channel] = .65
      const moved = sample(3, 3, 0).positions
      const view = lens(3, 3, 0)
      state[channel] = 0
      if (view.some((x, j) => x !== fixed[j])) throw Error('Local note changed camera')
      const width = window.geometry.frames.at(-1)[0][1]
      let amount = 0, moment = 0
      for (let j = 0; j < origin.length; j += 4) {
        const d = Math.abs(origin[j] - moved[j]) + Math.abs(origin[j + 1] - moved[j + 1])
        if (Math.floor(4 * j / origin.length) !== part && d) throw Error('Crest escaped voice')
        amount += d
        moment += d * ((j / 4) % width) / width
      }
      if (amount < 1) throw Error('Missing travelling crest')
      centres.push(moment / amount)
    }
    if ((centres[1] - centres[0]) * (part % 2 ? -1 : 1) < .3) throw Error('Crest did not propagate')
  }
  const result = []
  for (let from = 0; from < 4; from++) {
    for (let to = from + 1; to < 4; to++) {
      // Follow the camera through the opening, quarter turns and release.
      // At equal mixer increments its speed should not jump by a quarter
      // pixel on a 1000 px half-axis when the outermost strand changes.
      for (const t of [0.15, 0.25, 0.75, 0.95]) {
        const before = lens(from, to, t - 0.002)
        const here = lens(from, to, t)
        const after = lens(from, to, t + 0.002)
        for (let i = 0; i < 4; i++) {
          const delta = after[i] - 2 * here[i] + before[i]
          if (!(Math.abs(delta) < 0.00025))
            throw Error('Camera speed changed abruptly ' + JSON.stringify({ from, to, t, i, delta }))
        }
      }
      const { value: centre, positions } = sample(from, to, 0.5)
      const { value: next, positions: ahead } = sample(from, to, 0.501)
      const travel = distance(positions, ahead)
      const span = Math.min(distance(positions, endpoints[from].positions), distance(positions, endpoints[to].positions))
      let lit = 0, newLight = 0, change = 0, total = 0
      for (let i = 0; i < centre.length; i++) {
        total += centre[i]
        change += Math.abs(next[i] - centre[i])
        if (centre[i] < 72) continue
        lit++
        if (endpoints[from].value[i] < 24 && endpoints[to].value[i] < 24) newLight++
      }
      result.push({ from, to, lit, novel: newLight / lit, motion: change / total, travel, span })
    }
  }
  // Change only the final chord step, keeping the opening, register,
  // clock and played notes fixed. The sleeping score must turn in 3D.
  paths[1][ending + 1] = 1
  const turn = distance(endpoints[1].positions, sample(1, 1, 0).positions)
  if (!(turn > 0.1)) throw Error('Sleep ignored the harmonic turn: ' + turn)
  if (distance(endpoints[0].positions, sample(0, 0, 0).positions) !== 0)
    throw Error('An inactive score changed the meditation')
  // The distance between the question and its answer should turn the
  // section in depth even at rest, with all played levels held fixed.
  paths[0][ending + 3] = 1
  const folded = sample(0, 0, 0).positions
  let depth = 0
  for (let i = 2; i < folded.length; i += 4)
    depth += (folded[i] - endpoints[0].positions[i]) ** 2
  const turnDepth = Math.sqrt(depth * 4 / folded.length)
  if (!(turnDepth > 0.07)) throw Error('Flat response to the phrase ending: ' + turnDepth)
  paths[0][ending + 3] = 0
  // The bow changes the sculpture. The four quicker highlights must
  // leave its coordinates intact and illuminate distinct regions.
  const still = endpoints[0]
  paths[0][character + 2] = .7
  if (!(distance(still.positions, sample(0, 0, 0).positions) > .05))
    throw Error('Meditation ignored the colour of the strings')
  paths[0][character + 2] = 0
  const lights = []
  for (let voice = 0; voice < 4; voice++) {
    state[sheen + voice] = .55
    const bright = sample(0, 0, 0).positions
    state[sheen + voice] = 0
    if (distance(still.positions, bright)) throw Error('A highlight moved the fold')
    let energy = 0
    const delta = new Float32Array(bright.length / 4)
    for (let i = 0; i < delta.length; i++) {
      const j = i * 4 + 3
      delta[i] = bright[j] - still.positions[j]
      energy += delta[i]
    }
    if (!(energy > 0)) throw Error('Dark voice ' + voice)
    for (let i = 0; i < delta.length; i++) delta[i] /= energy
    for (const earlier of lights) {
      let gap = 0
      for (let i = 0; i < delta.length; i++) gap += Math.abs(delta[i] - earlier[i])
      if (!(gap > .3)) throw Error('Indistinguishable voice lights ' + voice)
    }
    lights.push(delta)
  }
  // Isolate the rhythmic contribution. Identical support, voices and
  // camera time must still let a displaced attack turn the Pulse folds.
  paths[2][character + 3] = 0.6
  const rhythmTurn = distance(endpoints[2].positions, sample(2, 2, 0).positions)
  if (!(rhythmTurn > 0.1)) throw Error('Pulse ignored the attack pattern: ' + rhythmTurn)
  if (distance(endpoints[0].positions, sample(0, 0, 0).positions) !== 0)
    throw Error('Pulse rhythm leaked into Meditation')
  paths[2][character + 3] = 0
  paths[1][ending + 1] = 0
  paths[1][character] = 0.7
  const bowTurn = distance(endpoints[1].positions, sample(1, 1, 0).positions)
  if (!(bowTurn > 0.1)) throw Error('Sleep ignored the sounding strings: ' + bowTurn)
  paths[1][character] = 0
  paths[1][character + 3] = 0.8
  const late = sample(1, 1, 0)
  const sum = values => values.reduce((a, b) => a + b, 0)
  const glow = sum(late.value) / sum(endpoints[1].value)
  if (!(glow > 0.45 && glow < 0.9)) throw Error('Unexpected late Sleep light: ' + glow)
  paths[1][character + 3] = 0
  // Exchange the measured delay channels without changing any notes.
  // The reflected highlights must favour opposite sides of the same loop.
  state[reflections] = 0.7
  const left = sample(2, 2, 0)
  state[reflections] = 0
  state[reflections + 1] = 0.7
  const right = sample(2, 2, 0)
  state[reflections + 1] = 0
  const light = [0, 0]
  for (let i = 0; i < w * h; i++) light[Number(i % w >= w / 2)] += left.value[i] - right.value[i]
  if (!(light[0] > 0 && light[1] < 0)) throw Error('Stereo echo did not travel: ' + light)
  state[reflections + 3] = 0.7
  const trail = distance(right.positions, sample(2, 2, 0).positions)
  if (!(trail > 0.001 && trail < 0.02)) throw Error('Unexpected echo bend: ' + trail)
  state[reflections + 3] = 0
  // Keep the Pulse pose and energy fixed. Register lifts the accent,
  // while support from a simultaneous bass connects a different fold.
  const pulse = endpoints[2]
  const chordHeights = []
  for (const [height, support] of [[-.32, .16], [.32, .16], [.32, .4]]) {
    state.set([.5, height, support, .1], chordLight)
    const lit = sample(2, 2, 0)
    if (distance(lit.positions, pulse.positions) || sum(lit.value) <= sum(pulse.value))
      throw Error('Pulse chord must light the existing threads')
    let energy = 0, moment = 0
    for (let i = 3; i < lit.positions.length; i += 4) {
      const extra = lit.positions[i] - pulse.positions[i]
      energy += extra
      moment += extra * lit.positions[i - 2]
    }
    chordHeights.push(moment / energy)
  }
  if (!(chordHeights[1] > chordHeights[0] && Math.abs(chordHeights[2] - chordHeights[1]) > .01))
    throw Error('Missing register or bass in chord response: ' + chordHeights)
  state.fill(0, chordLight, chordLight + 4)
  // At a fixed pose move only the light of a single played voice.
  // The fourth grid component is radiance, the other three are position.
  if (!Number.isInteger(glints)) throw Error('Missing voice light controls')
  for (const voice of [0, 1]) {
    const heights = []
    for (const note of [-0.6, 0.6]) {
      const start = glints + voice * 4
      state.set([0.6, 0.6 * note, 0.12, 0], start)
      const lit = sample(3, 3, 0)
      if (distance(endpoints[3].positions, lit.positions) !== 0)
        throw Error('A highlight moved the sheet')
      let energy = 0, moment = 0
      for (let i = 3; i < lit.positions.length; i += 4) {
        const extra = lit.positions[i] - endpoints[3].positions[i]
        if (Math.floor(4 * i / lit.positions.length) !== voice && extra !== 0)
          throw Error('Light crossed to a different voice')
        energy += extra
        moment += extra * lit.positions[i - 2]
      }
      if (!(energy > 0 && sum(lit.value) > sum(endpoints[3].value)))
        throw Error('Missing light from voice ' + voice)
      heights.push(moment / energy)
      state.fill(0, start, start + 4)
    }
    if (!(heights[1] > heights[0])) throw Error('Inverted register on sheet ' + voice)
  }
  // Exchange two fingers at constant total pressure and bus level.
  paths[3][character] = 0.55
  const low = sample(3, 3, 0).positions
  paths[3][character] = 0
  paths[3][character + 2] = 0.55
  const high = sample(3, 3, 0).positions
  if (!(distance(low, high) > 0.1)) throw Error('Neon ignored the pressure inside a chord')
  for (let i = 0; i < 3; i++)
    if (distance(endpoints[i].positions, sample(i, i, 0).positions) !== 0)
      throw Error('Neon pressure changed an inactive score ' + i)
  paths[3][character + 2] = 0
  // Hold the last string chord in memory. Bringing its sound back
  // should pull only its own sheet, even with the clock frozen.
  const strings = 68 + 2 * 4
  state[strings + 1] = 0.8
  const rest = sample(3, 3, 0).positions
  state[strings + 2] = 0.6
  const sounding = sample(3, 3, 0).positions
  const stride = rest.length / 4
  for (let i = 0; i < 4; i++) {
    const sheet = (grid) => grid.subarray(i * stride, (i + 1) * stride)
    const pull = distance(sheet(rest), sheet(sounding))
    if (i === 2 ? pull < 0.05 : pull !== 0)
      throw Error('Unexpected Neon chord response on sheet ' + i + ': ' + pull)
  }
  // Refilter a single HDR image. A one-pixel change in effective width
  // must not switch the whole halo to a different blur radius.
  const filter = window.filterProgram
  const spread = gl.getUniformLocation(filter, 'spread')
  if (!spread) throw Error('Missing optical scale')
  gl.useProgram(filter)
  const filtered = width => {
    gl.uniform1f(spread, Math.log2(width / (1008 * 1.12)))
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    const pixels = new Uint8Array(w * h * 4)
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    return pixels
  }
  const change = (a, b) => {
    let light = 0, delta = 0
    for (let k = 0; k < a.length; k++) if (k % 4 !== 3) {
      light += a[k]
      delta += Math.abs(b[k] - a[k])
    }
    return delta / light
  }
  for (const width of [1053, 1201]) {
    const step = change(filtered(width), filtered(width + 1))
    if (!(step < 0.002)) throw Error('Abrupt halo at ' + width + ': ' + step)
  }
  if (!(change(filtered(720), filtered(1600)) > 0.01)) throw Error('Unresponsive halo')
  if (gl.getError()) throw Error('Failed to read morph pixels')
  return result
}

// Follow one moving finger across a command. The mixer has not yet
// turned, so the outgoing shape should still have its old velocity.
async function departure(packets) {
  const rev = document.querySelector('meta[name=forma-revision]')?.content
  const art = await import('./art.js' + (rev ? '?v=' + rev : ''))
  const gl = document.querySelector('.shape canvas').getContext('webgl2')
  const program = gl.getParameter(gl.CURRENT_PROGRAM)
  const fingers = gl.getUniformLocation(program, 'fingers')
  let time = 0, stamp = performance.now(), next, index = 0
  window.requestAnimationFrame = f => { next = f; return 1 }
  window.cancelAnimationFrame = () => { next = null }
  art.animate(true, () => time, false)
  art.draw(3, false)
  const key = gl.getUniformLocation(program, 'glint[1]')
  // Freeze immediately after an attack, before its light has risen.
  // The audio clock stops on pause but continues while the tab is hidden.
  for (const action of ['pause', 'hide', 'resume-hidden']) {
    const note = { ...packets[1], keys: 0.02, keysRange: 60 * 129 }
    time = note.at
    art.respond(note)
    next(stamp += 16)
    if (action !== 'hide') art.animate(false, () => time, false, false, true)
    if (action !== 'pause') art.animate(false, () => time, false, true)
    if (next) throw Error('A frozen display requested another frame')
    stamp += 5000
    if (action === 'hide') time += 5
    if (action === 'resume-hidden') time += 0.2
    art.animate(true, () => time, false)
    for (let k = 0; k < 10; k++) {
      time += 0.016
      art.respond({ ...note, at: time, keysRange: 0 })
      next(stamp += 16)
    }
    const light = gl.getUniform(program, key)[0]
    if (action === 'pause' ? light < 0.25 : light !== 0) throw Error(action + ' light: ' + light)
    art.animate(false, () => time, true)
    time = 0
    art.animate(true, () => time, false)
  }
  function read(at) {
    stamp += (at - time) * 1000
    time = at
    while (index < packets.length && packets[index].at <= at + .016) art.respond(packets[index++])
    next(stamp)
    return gl.getUniform(program, fingers)[0]
  }
  const start = read(1.968), here = read(1.984)
  art.draw(1, true)
  const end = read(2)
  const delayed = read(2.384)
  art.animate(false, () => time, true)
  return [here - start, end - here, delayed - here]
}

const packets = []
const chord = offline({ mode: 3, seed: 782357, watch: true, report: p => {
  if (p.type === 'meter') packets.push(p)
} })
for (let i = 0; i < 2.4 * chord.rate / 128; i++) chord.run()

const child = process.argv[2] ? null : spawn(
  fileURLToPath(new URL('../target/release/forma', import.meta.url)), ['--port', '0', '--parent-pipe'],
)
const site = child ? (await once(child.stdout, 'data'))[0].toString().trim() : process.argv[2]
try {
  for (const engine of [chromium, webkit]) {
    const browser = await engine.launch({ headless: true })
    try {
      const page = await browser.newPage({ viewport: { width: 920, height: 660 }, reducedMotion: 'reduce' })
      const issues = []
      page.on('pageerror', err => issues.push(err.message))
      page.on('request', request => {
        if (!request.url().startsWith(site) || /\.(png|jpe?g|avif|webp|gif|mp4|webm)(\?|$)/i.test(request.url()))
          issues.push(request.url())
      })
      await page.addInitScript(observe)
      for (const [index, mode] of ['meditate', 'sleep', 'pulse', 'neon'].entries()) {
        for (const proof of [false, true]) {
          const target = new URL(site)
          if (proof) target.search = '?mesh=1&seed=5691'
          target.hash = mode
          await page.goto(target.href)
          await page.waitForSelector('body[data-mode="' + index + '"] .shape canvas')
          const result = await page.evaluate(() => {
            const gl = document.querySelector('.shape canvas').getContext('webgl2')
            // Verify actual light above reference white, not just the
            // requested storage format. This readback is test-only.
            gl.bindFramebuffer(gl.READ_FRAMEBUFFER, window.resolved)
            const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight
            const light = new Float32Array(w * h * 4)
            gl.readPixels(0, 0, w, h, gl.RGBA, gl.FLOAT, light)
            gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
            let peak = 0, bright = 0, minimum = 0, opacity = 0
            for (let i = 0; i < light.length; i += 4) {
              const level = Math.max(light[i], light[i + 1], light[i + 2])
              minimum = Math.min(minimum, light[i], light[i + 1], light[i + 2], light[i + 3])
              opacity = Math.max(opacity, light[i + 3])
              peak = Math.max(peak, level)
              if (level > 1) bright++
            }
            const sw = Math.round(w / 4), sh = Math.round(h / 4)
            const layers = new Float32Array(sw * sh * 4)
            gl.bindFramebuffer(gl.READ_FRAMEBUFFER, window.shadowGrid)
            gl.readPixels(0, 0, sw, sh, gl.RGBA, gl.FLOAT, layers)
            gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
            const density = [0, 0, 0, 0]
            for (let i = 0; i < layers.length; i++) {
              density[i % 4] += layers[i]
              minimum = Math.min(minimum, layers[i])
            }
            return { ...window.geometry, peak, bright, minimum, opacity, density, error: gl.getError(),
              revision: document.querySelector('meta[name=forma-revision]')?.content }
          })
          const why = JSON.stringify({ engine: engine.name(), mode, proof, result })
          if (process.argv[3]) assert.equal(result.revision, process.argv[3], why)
          assert.equal(result.error, 0, why)
          assert(Number.isFinite(result.peak) && result.peak > 1 && result.bright > 100, why)
          // Extinction lives in the four depth intervals, separate from
          // the linear light buffer. Its channels must all be physical.
          assert(result.minimum >= 0 && result.opacity === 0, why)
          assert(result.density.every(x => Number.isFinite(x) && x > 0), why)
          assert.equal(result.uploads, 0, why)
          assert.equal(result.other, 0, why)
          assert(result.frames.length > 0, why)
          assert.deepEqual(result.storage.slice(0, 4), [
            [152, 256, 'rgba32', 1], [152, 256, 'rgba16', 1], [152, 256, 'rg32', 1], [1, 1, 'rgba32', 1],
          ], why)
          assert.equal(result.textures, result.storage.length, why)
          assert(result.textures >= 6 && result.textures <= 4 + 2 * result.frames.length, why)
          for (let i = 4; i < result.storage.length; i += 2) {
            const [w, h, format, levels] = result.storage[i + 1]
            assert.deepEqual(result.storage[i], [Math.round(w / 4), Math.round(h / 4), 'rgba16', 1], why)
            assert(format === 'rgba16' && levels === 1 + Math.floor(Math.log2(w)), why)
            if (i > 4) assert.notDeepEqual(result.storage[i + 1], result.storage[i - 1], why)
          }
          for (const frame of result.frames) {
            const guides = proof ? [['lines', 4, 152, true], ['points', 4, 16, true]] : []
            assert.deepEqual(frame, [
              ['positions', 152, 256], 'camera', 'clear', ['density', 14336],
              'clear', ['scatter', 14336 + 151552], ['strands', 608, 304, false],
              ...guides, 'mipmaps', 'filter',
            ], why)
          }
          if (mode === 'pulse' && !proof) {
            // Resize the live canvas. The sampling density follows CSS
            // width, and there is no surface under the player controls.
            await page.setViewportSize({ width: 390, height: 844 })
            await page.waitForFunction(() => window.geometry.frames.at(-1)?.[6]?.[1] === Math.round(608 * .76))
            const small = await page.evaluate(() => {
              const canvas = document.querySelector('.shape canvas')
              const box = canvas.getBoundingClientRect()
              const stage = document.querySelector('.stage').getBoundingClientRect()
              return {
                calls: window.geometry.frames.at(-1),
                centre: box.y + box.height / 2 - stage.y - stage.height / 2,
                height: box.height,
                width: canvas.width,
                error: canvas.getContext('webgl2').getError(),
              }
            })
            assert.equal(small.error, 0)
            assert(Math.abs(small.centre) < 1.5 && small.height < 300 && small.width <= 720)
            const cloud = Math.round(14336 * .76)
            assert.deepEqual(small.calls.slice(3, 7), [
              ['density', cloud], 'clear', ['scatter', cloud + Math.round(151552 * .76)],
              ['strands', Math.round(608 * .76), 304, false],
            ])
            await page.setViewportSize({ width: 667, height: 375 })
            await page.waitForFunction(() => {
              const box = document.querySelector('.shape canvas').getBoundingClientRect()
              const stage = document.querySelector('.stage').getBoundingClientRect()
              const centre = stage.left + stage.width / 2
              return centre < innerWidth / 3 && Math.abs(box.left + box.width / 2 - centre) < 1.5
            })
            const landscape = await page.locator('.shape canvas').boundingBox()
            // The diffuse margin may extend off screen. Keep the inner
            // 86 percent containing the strokes inside the left column.
            assert(landscape.x + 0.07 * landscape.width >= 0, JSON.stringify(landscape))
            await page.setViewportSize({ width: 920, height: 660 })
          }
          if (mode === 'meditate' && !proof) {
            const pairs = await page.evaluate(morphs)
            for (const pair of pairs) {
              assert(pair.span > 0.1 && pair.travel > 0 && pair.travel < 0.02 * pair.span, JSON.stringify(pair))
              assert(pair.lit > 1000 && pair.novel > 0.04, JSON.stringify(pair))
              assert(pair.motion > 0 && pair.motion < 0.18, JSON.stringify(pair))
            }
            console.log(engine.name(), 'morphs', pairs.map(p => p.novel.toFixed(3)).join(' '))
          }
          console.log(engine.name(), mode, proof ? 'guides' : 'strands', 'linear peak',
            result.peak.toFixed(2), 'above white', result.bright, 'no texture or buffer uploads')
        }
      }
      await page.emulateMedia({ reducedMotion: 'no-preference' })
      await page.goto(site + '#neon')
      await page.waitForSelector('.shape canvas')
      const [before, after, delayed] = await page.evaluate(departure, packets)
      assert(before > 0 && Math.abs(after - before) < 0.1 * before, JSON.stringify({ before, after }))
      // A missed run of display frames cannot stretch the 200 ms decay.
      const expected = before * (.2 / .016) * (1 - Math.exp(-.4 / .2))
      assert(Math.abs(delayed - expected) < .01 * expected, JSON.stringify({ delayed, expected }))
      assert.deepEqual(issues, [])
    } finally { await browser.close() }
  }
} finally { child?.stdin.end() }
