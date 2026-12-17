import { filaments } from './filaments.js'
import { Motion } from './motion.js'
const palettes = [
  ['#359dbe', '#5bd9be', '#c7ffdb', '#e4ffb8', '#77ebcb', '#0ab8bd', '#359dbe'],
  ['#443afa', '#6f71fd', '#ba93ff', '#e4ddff', '#659aff', '#3e59ff', '#443afa'],
  ['#915aff', '#7664ff', '#f273f2', '#fff3da', '#ff8d88', '#fe507f', '#915aff'],
  ['#26c4d5', '#5df9ff', '#b6f3ff', '#ffe0a0', '#ffad3e', '#ed6032', '#26c4d5'],
]
const tones = palettes.map(
  (p) =>
    new Float32Array(
      p.flatMap((color) =>
        [1, 3, 5].map((i) => Math.pow(parseInt(color.slice(i, i + 2), 16) / 255, 1.42)),
      ),
    ),
)
const geometry = [
  [344, 223, 0.45],
  [408, 152, 1.65],
  [397, 199, 2.54],
  [415, 180, 3.73],
]
const shape = document.querySelector('.shape')
const canvas = document.createElement('canvas')
shape.append(canvas)
const gl = canvas.getContext('webgl2', {
  alpha: true,
  antialias: true,
  powerPreference: 'low-power',
  depth: false,
})
const music = new Motion()
const profile = new Float32Array(4),
  dye = new Float32Array(21),
  v = new Float32Array(8)
let render,
  mode,
  source,
  target,
  clock,
  active = false,
  animation = 0,
  last = -100,
  transition = -1
function resize() {
  const bounds = shape.getBoundingClientRect()
  const width = Math.min(
    1712,
    Math.max(
      720,
      Math.round(Math.min(bounds.width, bounds.height * 1.68) * devicePixelRatio * 1.35),
    ),
  )
  if (canvas.width !== width) {
    canvas.width = width
    canvas.height = Math.round(width / 1.68)
    if (target && render) render(profile, dye, v)
  }
}
function init() {
  if (!gl) return
  render = filaments(gl)
  resize()
  if (target) render(profile, dye, v)
  if (active || transition >= 0) schedule()
}
canvas.addEventListener('webglcontextlost', (e) => {
  e.preventDefault()
  render = null
})
canvas.addEventListener('webglcontextrestored', init)
new ResizeObserver(resize).observe(shape)
init()
function schedule() {
  if (!animation && render) animation = requestAnimationFrame(frame)
}
function frame(now) {
  animation = 0
  if (!render) return
  const moving = active && music.count > 0
  if (moving && now - last < 1000 / [30, 24, 60, 30][mode] - 1.3) {
    schedule()
    return
  }
  if (moving) v.set(music.at(clock(now)))
  if (transition >= 0) {
    const t = Math.min(1, Math.max(0, (now - transition) / 1160)),
      u = t * t * (3 - 2 * t)
    for (let j = 0; j < 4; j++)
      profile[j] = source.profile[j] + u * (target.profile[j] - source.profile[j])
    for (let j = 0; j < 21; j++) dye[j] = source.dye[j] + u * (target.dye[j] - source.dye[j])
    if (t === 1) transition = -1
  }
  render(profile, dye, v)
  last = now
  if (moving || transition >= 0) schedule()
}
export function animate(enabled, readTime, end) {
  clock = readTime
  if (end && v.some((x) => x !== 0)) {
    music.clear()
    v.fill(0)
    if (target && render) render(profile, dye, v)
  }
  if (enabled === active) return
  active = enabled
  if (!active) {
    music.clear(end ? null : v)
    if (transition < 0) {
      cancelAnimationFrame(animation)
      animation = 0
    }
  } else schedule()
}
export function respond(packet) {
  if (!active) return
  music.push(packet, mode)
  schedule()
}
export function draw(index, seed, enabled) {
  const first = mode === undefined
  mode = index
  const offset = ((Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296
  source = { profile: profile.slice(), dye: dye.slice() }
  target = { profile: [...geometry[mode], offset * 1.15 - 0.58], dye: tones[mode] }
  if (first || !enabled || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    transition = -1
    dye.set(target.dye)
    profile.set(target.profile)
    if (render) render(profile, dye, v)
  } else {
    transition = performance.now()
    schedule()
  }
}
