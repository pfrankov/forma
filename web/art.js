import { Detail, studio } from './studio.js'
import { Motion, channels } from './motion.js'
import { offset, pathLength, shares } from './curve.js'

const shape = document.querySelector('.shape')
const stage = document.querySelector('.stage')
const margin = 1.12
const framing = new Float32Array([0.5, 0.5, margin, margin])
let centreX = 0, centreY = 0, zoom = 1, density = 1
const canvas = document.createElement('canvas')
shape.append(canvas)
const gl = canvas.getContext('webgl2', {
  alpha: true,
  antialias: false,
  powerPreference: 'low-power',
  depth: false,
})
const music = new Motion()
const weights = new Float32Array(4)
const values = new Float32Array(channels)
// When two modes overlap they still share the same sound clock, but an
// open strand and a closed one must retain their own control points.
const contour = values.subarray(offset)
const paths = Array.from({ length: 4 }, () => new Float32Array(pathLength))
// Each departing score can still be moving when a third is selected.
const destinations = paths.map(() => new Float32Array(pathLength))
const coast = new Float32Array(4)
const damping = .2
let position = 0
let render, mode, clock, blend
let caughtUp = false
let following = false
let suspended = false
const quality = new Detail()
let deferred = false, blocked = false
export const available = () => !!render && !blocked
const durations = [4200, 4700, 3710, 4060]
let active = false, animation = 0, last = -100, due = 0

// Integrate a smooth velocity ramp at each end. The middle keeps a
// steady speed, so long strokes never race across the screen halfway.
function glide(t) {
  const edge = 0.32
  const x = Math.min(t, 1 - t) / edge
  if (x >= 1) return (t - edge / 2) / (1 - edge)
  const ramp = edge * x * x * x * (1 - x / 2) / (1 - edge)
  return t < 0.5 ? ramp : 1 - ramp
}

function surface() {
  return render(weights, values, paths, quality.level, framing, density)
}
function paint() {
  if (mode === undefined || !render) return
  if (document.hidden) {
    deferred = true
    return
  }
  paths[mode].set(contour)
  // Each retry reduces detail by one level. A failed smallest target
  // suspends the meter until the foreground retry, resize or restore.
  let drawn = surface()
  while (!drawn && !gl.isContextLost() && quality.lower()) {
    fit()
    drawn = surface()
  }
  const changed = available() !== drawn
  blocked = !drawn
  if (changed) canvas.dispatchEvent(new Event('graphicschange'))
}
function fit() {
  const w = shape.clientWidth, h = shape.clientHeight
  if (!w || !h) return
  centreX = stage.offsetLeft + stage.clientWidth / 2
  centreY = stage.offsetTop + stage.clientHeight / 2
  // In a short landscape window the title occupies the right column.
  // Fit about the centre of the remaining stage, including the left edge.
  const room = 2 * Math.min(centreX, w - centreX)
  const size = Math.max(1, Math.min(room * 1.035, stage.clientWidth * 1.35, stage.clientHeight * 1.715))
  zoom = Math.max(1, Math.min(1.035 * w / size, 1.03 * h * 1.68 / size))
  // Limit the light buffer and its optical filter to the drawing.
  // Reserve space for its diffuse edge and for the fullscreen transition.
  const previous = density
  const span = size * margin
  density = Math.max(0.76, Math.min(1, span / 650))
  const scale = devicePixelRatio * (document.fullscreenElement ? zoom : 1.18)
  // Preserve the exact CSS bounds while dragging an edge. Reallocate
  // the texture only when crossing a step of 42 × 25 physical pixels.
  const width = Math.min(quality.width, Math.max(624, 42 * Math.round(span * scale / 42)))
  const height = Math.round(width / 1.68)
  canvas.style.width = span + 'px'
  canvas.style.height = span / 1.68 + 'px'
  canvas.style.left = (centreX - span / 2) + 'px'
  canvas.style.top = (centreY - span / 3.36) + 'px'
  const changed = previous !== density || canvas.width !== width || canvas.height !== height
  if (canvas.width !== width) canvas.width = width
  if (canvas.height !== height) canvas.height = height
  return changed
}
export function fullFrame() {
  const x = (shape.clientWidth / 2 - centreX) * zoom
  const y = (shape.clientHeight / 2 - centreY) * zoom
  return 'translate(' + x + 'px,' + y + 'px) scale(' + zoom + ')'
}
function resize() {
  if (document.hidden) {
    deferred = true
    return
  }
  const redraw = fit() || deferred || blocked
  deferred = false
  if (document.fullscreenElement)
    document.getElementById('player').style.setProperty('--framing', fullFrame())
  if (redraw) paint()
}
export function recover() {
  if (blocked && !document.hidden) resize()
}
function init() {
  if (!gl) return
  render = studio(gl)
  deferred = true
  resize()
  if (active || blend) schedule()
}
canvas.addEventListener('webglcontextlost', (event) => {
  event.preventDefault()
  render = null
})
canvas.addEventListener('webglcontextrestored', init)
document.addEventListener('fullscreenchange', resize)
document.addEventListener('visibilitychange', () => {
  if ((deferred || blocked) && !document.hidden) resize()
})
const observer = new ResizeObserver(resize)
observer.observe(shape)
observer.observe(stage)
init()

function schedule() {
  if (!animation && available() && !suspended && !document.hidden) animation = requestAnimationFrame(frame)
}
function resetCadence() {
  last = -100
  due = 0
  quality.reset()
}
function frame(now) {
  animation = 0
  if (!available() || suspended || document.hidden) return
  const moving = active && music.count > 0
  // Follow the display up to 120 Hz. Keep fractional frame time across
  // refreshes, including when a delayed frame misses its deadline.
  if (now + 0.65 < due) {
    schedule()
    return
  }
  const period = 1000 / 120
  due = (now - due > period ? now : due) + period
  // Preserve the display cadence across a short gap between measurements.
  // Once the latest pose is visible there is nothing left to draw. After
  // two 48 kHz meter intervals let the next packet wake the display.
  if (caughtUp && moving && !blend) {
    if (now - last < 32) schedule()
    else resetCadence()
    return
  }
  // Do not start a recovery trial in the middle of a score change.
  if (last > 0 && quality.update(now - last, moving && !blend && weights[mode] > 0.985)) fit()
  if (moving) {
    const audible = clock(now)
    const elapsed = Math.max(0, audible - position)
    position = audible
    values.set(music.at(audible))
    caughtUp = !music.pending(audible)
    if (following) {
      // Interpolating the four components independently can introduce a
      // small sum error. Normalise before transforming any positions.
      let sum = 0
      for (let i = 0; i < 4; i++) sum += values[shares + i]
      for (let i = 0; i < 4; i++) {
        weights[i] = values[shares + i] / sum
        if (!weights[i] || coast[i] <= 0) continue
        const path = paths[i], goal = destinations[i]
        const advance = Math.min(elapsed, coast[i])
        const rate = 1 - Math.exp(-advance / damping)
        for (let j = 0; j < pathLength; j++) path[j] += (goal[j] - path[j]) * rate
        coast[i] -= advance
      }
    }
  }
  if (blend) {
    // Only the unplayed preview needs a display clock.
    if (blend.at !== null) blend.elapsed += Math.min(48, Math.max(0, now - blend.at))
    blend.at = now
    const t = Math.min(1, blend.elapsed / blend.duration)
    const u = glide(t)
    const drift = blend.carry * (1 - Math.exp(-blend.elapsed / 120))
    for (let i = 0; i < 4; i++) {
      const start = blend.from[i] * (1 - drift) + (i === blend.previous ? drift : 0)
      weights[i] = start * (1 - u) + (i === mode ? u : 0)
    }
    if (t === 1) blend = null
  }
  paint()
  if (moving || blend) {
    last = now
    schedule()
  } else resetCadence()
}
export function animate(enabled, readTime, end, hidden = false, paused = false) {
  clock = readTime
  if (end && (music.count || values.some(x => x !== 0))) {
    music.clear()
    values.fill(0)
    coast.fill(0)
    position = 0
    for (const path of paths) path.fill(0)
    if (following) {
      weights.fill(0)
      weights[mode] = 1
      following = false
    }
    paint()
  }
  // A suspended audio clock retains the pending attacks and their
  // envelopes. A hidden display can miss notes while that clock runs.
  if (!enabled && !paused && !end && (active || (hidden && music.count))) music.clear(values)
  if (!active && enabled) {
    if (blend) {
      following = true
      blend = null
    }
    if (!music.count) music.begin(weights)
  }
  active = enabled
  suspended = hidden || paused
  if (suspended || (!active && !blend)) {
    if (blend) blend.at = null
    cancelAnimationFrame(animation)
    animation = 0
    resetCadence()
  } else if (blend || music.count) schedule()
}
export function respond(packet) {
  if (!active) return
  caughtUp = false
  music.push(packet, mode)
  schedule()
}
export function draw(index, enabled) {
  if (mode === index) return
  if (mode !== undefined && active && enabled && weights[mode] && music.count > 1) {
    // Estimate velocity over the last audible 16 ms before select()
    // changes the contour. The exponential tail starts at that velocity.
    const sample = .016
    const before = music.at(position - sample)
    const goal = destinations[mode]
    for (let j = 0; j < pathLength; j++)
      goal[j] = contour[j] + (contour[j] - before[offset + j]) * (damping / sample)
    coast[mode] = 7 * damping
  }
  coast[index] = 0
  if (!weights[index]) paths[index].fill(0)
  contour.set(paths[index])
  caughtUp = false
  music.select(contour)
  following = false
  if (mode === undefined || !enabled || suspended || document.hidden || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    document.documentElement.style.setProperty('--scene-time', '0ms')
    blend = null
    weights.fill(0)
    weights[index] = 1
    mode = index
    paint()
  } else if (active) {
    // The next frames use the actual four mixer shares at output time.
    // A retarget continues from those same coordinates.
    document.documentElement.style.setProperty('--scene-time', '4200ms')
    mode = index
    following = true
    schedule()
  } else {
    // If the listener changes course during a morph, let the old
    // motion coast briefly instead of freezing at the interruption.
    let carry = 0
    if (blend) {
      const u = glide(blend.elapsed / blend.duration)
      const ahead = glide(Math.min(1, (blend.elapsed + 120) / blend.duration))
      carry = (ahead - u) / Math.max(0.0001, 1 - u)
    }
    document.documentElement.style.setProperty('--scene-time', durations[index] + 'ms')
    blend = { from: weights.slice(), previous: mode, carry,
      at: performance.now(), elapsed: 0, duration: durations[index] }
    mode = index
    schedule()
  }
}
