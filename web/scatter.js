import { sampling } from './filaments.js'

// Both passes use the same truncated Gaussian, vanishing at its rim.
export const spot = `#version 300 es
precision highp float;
in vec4 flux;
out vec4 color;
void main() {
  vec2 r = gl_PointCoord * 2. - 1.;
  color = flux * max(0., exp2(-7. * dot(r, r)) - .0078125);
}
`

// The diffuse population also casts soft shadows at quarter resolution.
export const density = sampling + `
out vec4 flux;
void main() {
  int id = gl_VertexID;
  vec2 cell = sampleAt(id);
  vec2 uv = address(cell.x, cell.y, float(id % 4));
  vec4 p = readMap(uv);
  float d = min(maxDiameter, max(4., unit * 36.));
  float weight = 113764. * unit * unit / (population.x * d * d);
  float depth = clamp(p.z, -.75, .75);
  flux = max(vec4(0.), 1. - 2. * abs(depths - depth)) * weight;
  gl_Position = vec4(2. * project(p.xyz, texelFetch(lens, ivec2(0), 0)) / viewport, 0., 1.);
  gl_PointSize = d;
}
`

export const scatter = sampling + `
out vec4 flux;
void main() {
  // Keep the fine samples independent of the number of diffuse ones.
  int id = gl_VertexID;
  bool mist = float(id) < population.x;
  if (!mist) id += 260000 - int(population.x);
  vec4 r = seeds(id + 570);
  vec4 b = seeds(id + 13624);
  float g = float(id % 4);
  vec2 cell = sampleAt(id);
  float t = cell.x, v = cell.y;
  vec2 uv = address(t, v, g);
  vec4 p = readMap(uv);
  vec2 pos = project(p.xyz, texelFetch(lens, ivec2(0), 0));
  // Defocus follows depth. A few samples drift from the centreline.
  float radius = (.021 + 1.68 * pow(b.x, 5.)) * (.23 + 1.02 * b.w);
  float drift = phase * .56 + 6.28 * r.z + g;
  float l = sin(17. * v + 6. * t + g);
  pos += radius * unit * (mist ? 12. : 19.) * vec2(cos(drift), sin(drift));
  float defocus = .96 * abs(p.z - .31);
  float d = mist ? unit * (9.6 + 12. * b.y + 3. * defocus)
                 : (3.1 + unit * (.43 + 4.28 * defocus * defocus + .88 * b.y * b.y));
  d = min(maxDiameter, d);
  vec4 dyeValue = pigment(uv);
  // Integrate the same light over the footprint even when the device
  // changes the drawing resolution or number of active samples.
  float energy = mist ? 35372. / population.x
                      : (.17 + 2.31 * pow(b.z, 16.) * (.36 + .68 * dyeValue.w)) * (180224. / population.y);
  float edge = smoothstep(0., .075, 1. - abs(t * 2. - 1.));
  vec3 col = dyeValue.rgb;
  col = mix(col * col, col, .71);
  float gain = energy * unit * unit * 8. / (d * d);
  float emphasis = .57 + .53 * pow(.5 + .5 * l, 2.) + .38 * pow(.5 + .5 * cos(47. * t + 3. * g), 5.);
  vec3 lum = col * max(p.w, 0.) * edge * emphasis;
  float spark = cos(25. * v + 6.4 * t + g + .46 * phase);
  float streak = .62 + 1.34 * pow(.5 + .5 * spark, 3.);
  float exposure = gain * transmission(pos, p.z) * detailLight(pos);
  flux = vec4(lum * exposure * (mist ? 1. : streak), 0.);

  gl_Position = vec4(2. * pos / viewport, 0., 1.);
  gl_PointSize = d;
}
`
