export const sampling = `#version 300 es
precision highp float;
uniform vec2 mesh, viewport;
uniform vec4 frame;
uniform vec2 population;
uniform float phase, unit, divider, maxDiameter;
uniform highp sampler2D dye, shadow, map, lens;
const vec4 depths = vec4(-.75, -.25, .25, .75);

// Add optical density in four overlapping depth intervals. Interpolate
// the occlusion of the camera ray and a second, offset ray to the key.
float transmission(vec2 pos, float depth) {
  vec2 xy = pos / viewport + .5;
  vec4 density = textureLod(shadow, xy, 0.);
  vec4 slope = textureLod(shadow, xy + vec2(-.009, .016), 0.);
  vec4 separation = smoothstep(vec4(.12), vec4(.58), depths - depth);
  float line = dot(density, separation);
  float key = dot(slope, separation);
  return (.042 + .958 * exp2(-16. * line)) * (.47 + .53 * exp2(-21. * key));
}

// An integer permutation fixes the samples to their strand throughout
// the performance. Increasing the population preserves every previous ID.
vec4 seeds(int id) {
  uvec4 r = uvec4(id) + uvec4(1, 12457, 3427, 68293);
  r = r ^ (r >> 16);
  r *= 0x7feb352du;
  r = r ^ (r >> 15);
  r *= 0x846ca68bu;
  r = r ^ (r >> 16);
  return vec4(r >> 8) * (1. / 16777216.);
}
// R2 in 32-bit fixed point, with an offset for each voice. The shorter
// sequences used under load still sample the entire luminous volume.
vec2 sampleAt(int id) {
  uint i = uint(id) >> 2u;
  uvec2 xy = i * uvec2(3242174889u, 2447445414u) + uint(id % 4) * uvec2(268435456u, 134217728u);
  return vec2(xy >> 8) * (.9998 / 16777216.) + .0001;
}
vec2 address(float t, float v, float g) {
  vec2 a = vec2(t, v) * mesh;
  a.y += g * (mesh.y + 1.);
  return a;
}
// All positions remain 32-bit. Use explicit interpolation to keep
// subpixel precision without requiring float texture filtering.
vec4 readMap(vec2 uv) {
  ivec2 i = ivec2(uv);
  vec2 f = fract(uv);
  vec4 a = texelFetch(map, i, 0), b = texelFetchOffset(map, i, 0, ivec2(1, 0));
  vec4 c = texelFetchOffset(map, i, 0, ivec2(0, 1)), d = texelFetchOffset(map, i, 0, ivec2(1));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
vec4 pigment(vec2 st) { return textureLod(dye, (st + .5) / vec2(mesh.x + 1., (mesh.y + 1.) * 4.), 0.); }

// Compress just the outermost excursions. Work in stage coordinates,
// independent of its overscan. The same derivative also keeps strand
// thickness correct in the corners.
vec2 project(vec3 p, vec4 shot, out vec2 slope) {
  vec2 halfSize = vec2(viewport.x / viewport.y, 1.);
  vec2 coord = (p.xy - shot.xy) * shot.zw / halfSize;
  vec2 fringe = max(abs(coord) - vec2(.802, .742), vec2(0.));
  vec2 width = vec2(.16, .15);
  vec2 rate = width / (width + fringe);
  slope = shot.zw * rate * rate / frame.zw;
  coord -= sign(coord) * fringe * (1. - rate);
  return (.5 * coord / frame.zw + frame.xy - .5) * viewport;
}
vec2 project(vec3 p, vec4 shot) {
  vec2 slope;
  return project(p, shot, slope);
}

// Fixed exposure in the linear light buffer. Dim the illustrated half
// only when the player is showing its sixteenth-note guides.
float detailLight(vec2 pos) { return 3.23 * (pos.x < divider ? .105 : 1.); }
`

export const strand = sampling + `
// The two vertices of a strip share a centre. Each column of the
// control field is sampled exactly once along the length of the stroke.
// A central difference in projected pixels gives its screen-space normal.
out vec3 light;
out float distanceToLine;
vec4 column(int x, float y) {
  ivec2 i = ivec2(x, int(y));
  return mix(texelFetch(map, i, 0), texelFetchOffset(map, i, 0, ivec2(0, 1)), fract(y));
}
void main() {
  int id = gl_InstanceID, x = gl_VertexID >> 1;
  vec4 r = seeds(id), b = seeds(id + 4217);
  float group = float(id % 4), t = float(x) / mesh.x;
  float row = fract((float(id >> 2) + .5) * .61803399 + group * .237 + .013 * (r.x - .5));
  float v = .041 + .918 * (row + .014 * sin(38. * row + .63 * group));
  float drift = t * 6. + r.z * 6.28 + .63 * phase;
  v += .008 * sin(drift) + .005 * cos(1.65 * drift + r.x * 3.1);

  vec2 uv = address(t, v, group);
  vec4 p = column(x, uv.y);
  vec4 shot = texelFetch(lens, ivec2(0), 0);
  float offset = .38 + pow(b.w, 3.) * 7.;
  float wave = drift + 2. * b.x;
  vec2 freeEnd = vec2(sin(wave), cos(1.47 * wave)) * unit * offset;
  vec2 slope;
  vec2 pos = project(p.xyz, shot, slope) + freeEnd;
  vec2 axis = column(min(int(mesh.x), x + 1), uv.y).xy - column(max(0, x - 1), uv.y).xy;
  axis *= slope;
  vec2 normal = vec2(-axis.y, axis.x) * inversesqrt(dot(axis, axis) + 1.e-10);
  float side = float((gl_VertexID & 1) * 2 - 1);
  float thick = .595 + unit * (.117 * r.w + min(1.9, 1.17 * (p.z - .3) * (p.z - .3)));
  distanceToLine = 2.15 * side;
  gl_Position = vec4(2. * (pos + normal * thick * distanceToLine) / viewport, 0., 1.);

  // Spread a defocused highlight over more pixels at constant energy.
  float streak = .15 + .85 * pow(.5 + .5 * cos(wave + 4. * r.y), 3.);
  float strength = (.50 + .96 * b.y) * (.24 + .76 * streak);
  // The twelve strongest fibres of each instrument keep their own
  // exposure. The finer ones divide the remaining light between them.
  float mass = id < 48 ? .58 : 57. / (population.x - 48.);
  float taper = smoothstep(0., .09, 1. - abs(t * 2. - 1.));
  light = pigment(uv).rgb * strength * taper * p.w * (mass * unit) / thick;
  light *= transmission(pos, p.z) * detailLight(pos);
}
`

export const ink = `#version 300 es
precision highp float;
in vec3 light;
in float distanceToLine;
out vec4 color;
void main() {
  float falloff = max(0., exp2(-1.52 * distanceToLine * distanceToLine) - .0075);
  color = vec4(light * falloff, 0.);
}
`

// The proof view samples the centre of each bundle on the same field.
export const guide = sampling + `
uniform bool marks;
uniform float intervals;
void main() {
  float t = float(gl_VertexID) / (marks ? intervals : mesh.x);
  vec2 uv = address(min(t, .99999), .5, float(gl_InstanceID));
  vec4 shot = texelFetch(lens, ivec2(0), 0);
  vec2 pos = project(readMap(uv).xyz, shot);
  gl_Position = vec4(2. * pos / viewport, 0., 1.);
  gl_PointSize = min(maxDiameter, 5.);
}
`

export const marker = `#version 300 es
precision highp float;
uniform bool marks;
out vec4 color;
void main() {
  if (marks) {
    vec2 r = gl_PointCoord * 2. - 1.;
    color = vec4(vec3(2., .91, .31) * (1. - smoothstep(.31, .97, dot(r, r))), 0.);
  } else
    color = vec4(.16, .61, 1.71, 0.);
}
`
