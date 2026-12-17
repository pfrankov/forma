import { accents, character, chordLight, ending, glints, knots, reflections, sheen, spans, wake } from './curve.js'
import { field } from './field.js'
import { guide, ink, marker, strand } from './filaments.js'
import { density, scatter, spot } from './scatter.js'

// Keep the control points, camera and derivative quads identical at all
// levels. Only the sampling density and size of the light buffer change.
const columns = 152, rows = 64
const detail = [
  { width: 1824, strips: 608, cloud: 14336, sparks: 151552 },
  { width: 1008, strips: 328, cloud: 8192, sparks: 81920 },
  { width: 480, strips: 148, cloud: 3584, sparks: 31744 },
]

// Degrade after sustained misses. A slower recovery trial restores one
// level at a time and backs off if the display is still under load.
export class Detail {
  level = 0
  fast = 0
  delay = 0
  slow = 0
  smooth = 0
  trial = false
  interval = 6000
  get width() { return detail[this.level].width }
  reset() {
    this.fast = this.delay = this.slow = this.smooth = 0
    this.trial = false
  }
  lower(force = false) {
    const lowest = detail.length - 1
    if (this.level >= lowest) return false
    if (this.trial) this.interval = Math.min(60000, 2 * this.interval)
    this.level = force ? lowest : this.level + 1
    this.reset()
    return true
  }
  update(ms, canRaise) {
    this.slow = ms > 39 ? Math.min(4, this.slow + (ms > 160 ? 2 : 1)) : 0
    this.smooth = ms <= 21 ? Math.min(60000, this.smooth + ms) : Math.max(0, this.smooth - 10 * ms)
    // A stable 30 or 50 Hz display need not shed detail. First check
    // for a cadence near 60 Hz, then allow some display jitter.
    // Cap each contribution so one long pause cannot exhaust the budget.
    if (this.fast < 8) {
      if (ms <= 18) this.fast++
    } else {
      this.delay = Math.max(0, Math.min(144, this.delay + Math.min(ms, 39) - 19.5))
    }
    if ((this.slow >= 4 || this.delay >= 144) && this.lower(this.slow >= 4 && ms > 65)) return true
    if (this.trial && this.smooth >= 3000) {
      this.trial = false
      this.interval = 6000
    }
    if (this.level && canRaise && this.smooth >= this.interval) {
      this.level--
      this.reset()
      this.fast = 8 // The previous level just sustained the faster cadence.
      this.trial = true
      return true
    }
    return false
  }
}

const full = new Float32Array([0.5, 0.5, 1, 1])
const screen = `#version 300 es
precision highp float;
out vec2 uv;
void main() {
  uv = vec2(gl_VertexID << 1 & 2, gl_VertexID & 2);
  gl_Position = vec4(uv * 2. - 1., 0., 1.);
}`

class GraphicsUnavailable extends Error {}

function program(gl, created, vs, fs) {
  const result = gl.createProgram()
  if (!result) throw new GraphicsUnavailable('Cannot allocate a WebGL program')
  created.push(result)
  for (const [kind, source] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
    const shader = gl.createShader(kind)
    if (!shader) throw new GraphicsUnavailable('Cannot allocate a WebGL shader')
    try {
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
        throw new GraphicsUnavailable(gl.getShaderInfoLog(shader))
      gl.attachShader(result, shader)
    } finally {
      gl.deleteShader(shader)
    }
  }
  gl.linkProgram(result)
  if (!gl.getProgramParameter(result, gl.LINK_STATUS))
    throw new GraphicsUnavailable(gl.getProgramInfoLog(result))
  return result
}

// Size the shot from spatial moments, independent of changing brightness.
// Smooth both zoom limits so the camera can change direction without a
// jump when two distant tips exchange places.
const camera = `#version 300 es
precision highp float;
uniform highp sampler2D guide;
uniform vec2 dims;
uniform vec4 scenes;
out vec4 view;
void main() {
  vec4 extent = vec4(0.);
  vec2 mass = vec2(0.);
  for (int j = 0; j < 24; j++) {
    for (int i = 0; i < 20; i++) {
      vec2 uv = vec2((float(i) + .5) / 20., (float(j % 6) + .5) / 6.);
      ivec2 p = ivec2(.5 + uv * dims);
      p.y += (j / 6) * (int(dims.y) + 1);
      vec2 xy = texelFetch(guide, p, 0).xy;
      vec4 d = max(vec4(xy, -xy), vec4(0.));
      mass += xy;
      d *= d;
      d *= d;
      d *= d;
      extent += d;
    }
  }
  vec4 edge = pow(extent / 480., vec4(.125)) * 1.376;
  vec2 middle = mix(.5 * (edge.xy - edge.zw), mass / 480., .23);
  vec2 halfSize = .5 * (edge.xy + edge.zw);
  vec2 floorSize = vec2(.49, .31), gapToFloor = floorSize - halfSize;
  vec2 size = .5 * (halfSize + floorSize + sqrt(gapToFloor * gapToFloor + .008));
  vec2 fit = vec2(1.26, .739) / size;
  float diff = fit.x - fit.y;
  float overall = .5 * (fit.x + fit.y - sqrt(diff * diff + .01));
  vec2 mag = mix(vec2(overall), fit, vec2(.56, .31 - .18 * scenes.y));
  vec2 limit = vec2(1.85, 1.57);
  vec2 gap = mag - limit;
  mag = .5 * (mag + limit - sqrt(gap * gap + .014));
  view = vec4(middle, mag);
}`

// All scattering precedes tone mapping. The broad halo uses a jitter-free
// four-tap filter with fractional LOD at every effective drawing scale.
const light = `#version 300 es
precision highp float;
uniform highp sampler2D source;
uniform float spread;
in vec2 uv;
out vec4 color;
vec3 glow(float l) {
  return textureLod(source, uv, max(0., l + spread)).rgb;
}
vec3 soft(float l) {
  float level = max(0., l + spread);
  vec2 stepUV = exp2(level) / vec2(textureSize(source, 0));
  vec2 a = vec2(.40, .66) * stepUV, b = vec2(.66, -.40) * stepUV;
  return .25 * (textureLod(source, uv + a, level).rgb + textureLod(source, uv - a, level).rgb +
                textureLod(source, uv + b, level).rgb + textureLod(source, uv - b, level).rgb);
}
void main() {
  vec3 base = textureLod(source, uv, 0.).rgb;
  vec3 sum = base + .107 * glow(1.65) + .18 * glow(3.1) + .19 * soft(4.8) + .23 * soft(6.3);
  vec3 hdr = sum * sum / (.2 * sum * sum + .68 * sum + .256);
  vec3 col = pow(hdr / (1. + .8 * hdr), vec3(.49));
  vec2 edge = min(uv, 1. - uv);
  col *= smoothstep(0., .09, edge.x) * smoothstep(0., .09, edge.y);
  color = vec4(col, max(col.r, max(col.g, col.b)));
}`

// Each target owns a fixed set of texture units. Rebuild immutable
// storage only on resize. A failed allocation leaves the target eligible
// for a smaller retry without having started a blended pass.
function target(gl, first, formats, mipmaps = false) {
  let buffer
  const outputs = formats.map((_, i) => gl.COLOR_ATTACHMENT0 + i)
  const textures = []
  let width = 0, height = 0
  function prepare(w, h) {
    buffer ??= gl.createFramebuffer()
    if (!buffer) return false
    if (width === w && height === h) return true
    width = height = 0
    gl.bindFramebuffer(gl.FRAMEBUFFER, buffer)
    for (let i = 0; i < formats.length; i++) {
      if (textures[i]) gl.deleteTexture(textures[i])
      const texture = textures[i] = gl.createTexture()
      if (!texture) return false
      const levels = mipmaps ? Math.floor(Math.log2(Math.max(w, h))) + 1 : 1
      const filter = formats[i] !== gl.RGBA16F ? gl.NEAREST : gl.LINEAR
      gl.activeTexture(gl.TEXTURE0 + first + i)
      gl.bindTexture(gl.TEXTURE_2D, texture)
      gl.texStorage2D(gl.TEXTURE_2D, levels, formats[i], w, h)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mipmaps ? gl.LINEAR_MIPMAP_LINEAR : filter)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, outputs[i], gl.TEXTURE_2D, texture, 0)
    }
    gl.drawBuffers(outputs)
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) return false
    width = w
    height = h
    return true
  }
  function begin() {
    gl.bindFramebuffer(gl.FRAMEBUFFER, buffer)
    gl.viewport(0, 0, width, height)
  }
  return { prepare, begin }
}

function controls(gl, id) {
  const slot = name => gl.getUniformLocation(id, name)
  const scenes = slot('scenes')
  gl.useProgram(id)
  gl.uniform2f(slot('mesh'), columns - 1, rows - 1)
  const signals = [
    ['flow', 4], ['style', 16], ['base', 20], ['bends[0]', 24, 16],
    ['ensemble', 40], ['roots', 44], ['touch', 48], ['tones[0]', 52, 12],
    ['movement', 64], ['parts[0]', 68, 16], ['wake[0]', wake, 4 * spans],
    ['flashes[0]', accents, 12], ['echo', reflections], ['sheen', sheen],
    ['chord', chordLight], ['glint[0]', glints, 8],
  ].map(([name, start, count = 4]) => [slot(name), start, count])
  const scores = ['strings', 'quiet', 'pattern', 'fingers'].map((name, i) => [
    slot(`contour[${i}]`), slot(`timing[${i}]`), slot(`path[${i * knots}]`), slot(`ending[${i}]`), slot(name),
  ])
  function draw(mix, signal, paths) {
    gl.uniform4fv(scenes, mix)
    for (let i = 0; i < signals.length; i++) {
      const [location, start, length] = signals[i]
      gl.uniform4fv(location, signal, start, length)
    }
    for (let i = 0; i < 4; i++) {
      if (!mix[i]) continue
      const [call, timing, line, answer, sound] = scores[i]
      gl.uniform4fv(call, paths[i], 0, 4)
      gl.uniform4fv(timing, paths[i], 4, 4)
      gl.uniform4fv(line, paths[i], 8, 4 * knots)
      gl.uniform4fv(answer, paths[i], ending, 4)
      gl.uniform4fv(sound, paths[i], character, 4)
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
  return { id, draw }
}

function brush(gl, id, inspect, maxDiameter) {
  const slot = name => gl.getUniformLocation(id, name)
  const viewport = slot('viewport'), frame = slot('frame')
  const scale = slot('unit'), phase = slot('phase'), count = slot('population')
  const divider = slot('divider'), marks = slot('marks'), intervals = slot('intervals')
  gl.useProgram(id)
  gl.uniform2f(slot('mesh'), columns - 1, rows - 1)
  gl.uniform1i(slot('dye'), 1)
  gl.uniform1i(slot('shadow'), 3)
  gl.uniform1i(slot('lens'), 4)
  gl.uniform1f(slot('maxDiameter'), maxDiameter)
  function bind(w, h, box, time, primary, secondary = 0) {
    gl.useProgram(id)
    gl.uniform2f(viewport, w, h)
    gl.uniform4fv(frame, box)
    gl.uniform1f(scale, w / (box[2] * 1008))
    gl.uniform1f(phase, time)
    gl.uniform2f(count, primary, secondary)
    gl.uniform1f(divider, inspect ? w * (box[0] - .5) : -w)
  }
  return { bind, marks, intervals }
}

export function studio(gl) {
  if (!gl.getExtension('EXT_color_buffer_float')) return null
  const sizes = gl.getParameter(gl.ALIASED_POINT_SIZE_RANGE)
  if (!sizes) return null
  const created = []
  try {
    return renderer(gl, (vs, fs) => program(gl, created, vs, fs), sizes[1])
  } catch (error) {
    gl.useProgram(null)
    for (const id of created) gl.deleteProgram(id)
    if (!(error instanceof GraphicsUnavailable)) throw error
    // Losing graphics must not prevent the audio player from loading.
    console.warn('WebGL unavailable', error.message)
    return null
  }
}

function renderer(gl, compile, maxDiameter) {
  const inspect = new URLSearchParams(location.search).get('mesh') === '1'
  const fieldMap = target(gl, 0, [gl.RGBA32F, gl.RGBA16F, gl.RG32F])
  const shadow = target(gl, 3, [gl.RGBA16F])
  const lens = target(gl, 4, [gl.RGBA32F])
  const image = target(gl, 5, [gl.RGBA16F], true)

  const layout = controls(gl, compile(screen, field))
  const focus = compile(screen, camera)
  gl.useProgram(focus)
  gl.uniform1i(gl.getUniformLocation(focus, 'guide'), 2)
  gl.uniform2f(gl.getUniformLocation(focus, 'dims'), columns - 1, rows - 1)
  const modes = gl.getUniformLocation(focus, 'scenes')
  const occlusion = brush(gl, compile(density, spot), false, maxDiameter)
  const particles = brush(gl, compile(scatter, spot), inspect, maxDiameter)
  const threads = brush(gl, compile(strand, ink), inspect, maxDiameter)
  const proof = inspect && brush(gl, compile(guide, marker), false, maxDiameter)
  const finish = compile(screen, light)
  const spread = gl.getUniformLocation(finish, 'spread')
  gl.useProgram(finish)
  gl.uniform1i(gl.getUniformLocation(finish, 'source'), 5)
  gl.clearColor(0, 0, 0, 0)
  gl.blendFunc(gl.ONE, gl.ONE)
  gl.useProgram(layout.id)

  return (mix, signal, paths, quality, box = full, density = 1) => {
    const d = detail[quality]
    const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight
    const sw = Math.max(1, Math.round(w / 4)), sh = Math.max(1, Math.round(h / 4))
    if (!w || !h || !fieldMap.prepare(columns, rows * 4) ||
        !lens.prepare(1, 1) || !shadow.prepare(sw, sh) || !image.prepare(w, h)) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      return false
    }
    fieldMap.begin()
    layout.draw(mix, signal, paths)
    lens.begin()
    gl.useProgram(focus)
    gl.uniform4fv(modes, mix)
    gl.drawArrays(gl.TRIANGLES, 0, 3)

    const fibres = Math.round(d.strips * density)
    const cloud = Math.round(d.cloud * density)
    const sparks = Math.round(d.sparks * density)
    shadow.begin()
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.enable(gl.BLEND)
    occlusion.bind(sw, sh, box, signal[4], cloud)
    gl.drawArrays(gl.POINTS, 0, cloud)
    image.begin()
    gl.clear(gl.COLOR_BUFFER_BIT)
    particles.bind(w, h, box, signal[4], cloud, sparks)
    gl.drawArrays(gl.POINTS, 0, cloud + sparks)
    threads.bind(w, h, box, signal[4], fibres)
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, columns * 2, fibres)
    if (proof) {
      gl.enable(gl.SCISSOR_TEST)
      gl.scissor(0, 0, Math.round(w * box[0]), h)
      proof.bind(w, h, box, signal[4], 4)
      gl.uniform1f(proof.intervals, knots - mix[1])
      gl.uniform1i(proof.marks, 0)
      gl.drawArraysInstanced(gl.LINE_STRIP, 0, columns, 4)
      gl.uniform1i(proof.marks, 1)
      gl.drawArraysInstanced(gl.POINTS, 0, knots, 4)
      gl.disable(gl.SCISSOR_TEST)
    }
    gl.disable(gl.BLEND)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.activeTexture(gl.TEXTURE5)
    gl.generateMipmap(gl.TEXTURE_2D)
    gl.useProgram(finish)
    gl.uniform1f(spread, Math.log2(w / (box[2] * 1008)))
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.useProgram(layout.id)
    return true
  }
}
