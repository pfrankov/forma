import { knots, spans, restingWidth } from './curve.js'

// One texel per control point. Each field contributes to a common
// position before lighting. There are no separate images to crossfade.
export const field = `#version 300 es
precision highp float;
const int knots = ${knots}, spans = ${spans};
const float restingWidth = ${restingWidth};
uniform vec4 scenes, flow, style, base, ensemble, roots, touch, movement;
uniform vec4 bends[4], tones[3], flashes[3], parts[4], wake[spans];
uniform vec4 echo, sheen, chord, glint[2];
uniform vec4 contour[4], timing[4], ending[4], path[4 * knots];
uniform vec4 strings, quiet, pattern, fingers;
uniform vec2 mesh;
layout(location = 0) out vec4 guide;
layout(location = 1) out vec4 dyes;
layout(location = 2) out vec2 composition;
const float pi = 3.14159265, tau = 6.283185307;
mat2 spin(float a) {
  float c = cos(a), s = sin(a);
  return mat2(c, s, -s, c);
}
float sq(float x) { return x * x; }
float gauss(float x) { return exp(-x * x); }
float cap(float x) { return clamp(x, 0., 1.); }

// t follows one fibre. v crosses the bundle. g is the instrument and k
// its signed distance from the middle of the four layers.
float t, v, g, h, k, time, sway, breath;
vec4 voice, call, rhythm, answer, tone, melody;
vec3 p = vec3(0.);
vec3 tint = vec3(0.);
float energy = 0.;
float response = 0., hue = 0.;
vec4 phrase = vec4(0.);

// A sixteenth has the same address throughout a handover. The open
// Sleep contour stores horizontal position too. Subtract its resting
// slope before applying the melody as a displacement.
void inputAt(int mode, float weight, vec4 material) {
  call = contour[mode];
  float lead = 1. + .64 * (1. - call.x);
  call.yzw *= lead;
  rhythm = timing[mode] * lead;
  answer = ending[mode] * lead;
  tone = material;
  float x = t * float(mode == 1 ? knots - 1 : knots);
  int i = int(floor(x)), start = mode * knots;
  melody = mix(path[start + i % knots], path[start + (i + 1) % knots], smoothstep(0., 1., fract(x)));
  if (mode == 1) melody.x = (melody.x - restingWidth * call.x * (2. * t - 1.)) * .54;
  phrase += weight * melody;
  hue += weight * (.34 * rhythm.y - .22 * answer.z + .25 * call.y + .21 * rhythm.w);
}

// The distribution of sounding notes bends the material slowly. The
// shorter afterglow of a pitch class changes radiance only.
float registerAt(int i) { return bends[i / 4][i % 4]; }
vec2 fifth(int i) { return vec2(tones[i / 4][i % 4], flashes[i / 4][i % 4]); }

// Sample the delayed envelopes with a quadratic B-spline. The current
// wave and its tail travel through the same coordinates at every FPS.
float current(float x) {
  x = clamp(x, 1., float(spans - 2));
  float f = fract(x);
  int i = int(x), part = int(g);
  float a = wake[i - 1][part], b = wake[i][part], c = wake[i + 1][part];
  return b + .5 * (sq(1. - f) * (a - b) + sq(f) * (c - b));
}

void articulation() {
  float angle = tau * t + .68 * v + .59 * k;
  float band = 15. * (.49 + .33 * sin(angle) + .16 * v);
  int j = int(band);
  float bend = mix(registerAt(j), registerAt(j + 1), smoothstep(0., 1., fract(band)));
  float colour = 12. * fract(t + .13 * v + .19 * g);
  int i = int(colour);
  vec2 pitch = mix(fifth(i), fifth((i + 1) % 12), smoothstep(0., 1., fract(colour)));
  float coast = cos(angle + .52 * movement.x);
  float swing = sin(angle + .58 * movement.y);
  float voiceRise = voice.z * (.57 * voice.x + .36 * voice.y * coast + .14 * voice.w);
  float finger = touch[int(g)];
  float along = mix(t, 1. - t, mod(g, 2.));
  float age = 1.42 + 6.3 * along + .38 * v;
  float wave = current(age);
  float impulse = wave - current(age + 2.52);
  // Connect a soft local travelling crease to the accumulated motion
  // of the voices. The longer release tilts each layer independently.
  float pressure = current(4.1 + 3.2 * along);
  float bendWeight = dot(scenes, vec4(.78, .46, .65, 1.));
  float stride = .79 * movement.z + .72 * movement.x + .29 * flow.y;
  float release = .69 * movement.y + .54 * movement.x;
  float phase = angle + stride;
  float fold = bendWeight * (pressure + .13 * impulse) * .211;
  p.y += (.49 + .51 * cos(phase)) * fold + .038 * impulse * coast;
  p.x -= .62 * fold * sin(phase + .62 * v);
  p.z += fold * cos(phase + .4 * v) + .061 * impulse * swing;
  p.yz = spin(.71 * fold * sin(2. * angle + .52 * movement.x) +
              .21 * bendWeight * sin(release + .72 * k)) * p.yz;
  p.xy = spin(.131 * sin(stride + .52 * k) * bendWeight) * p.xy;
  response += .32 * wave + .41 * impulse + .23 * bendWeight * wave * gauss(1.9 * sin(phase + .36 * v));
  float left = 1. - smoothstep(-.77, .77, p.x);
  float reflected = mix(echo.w, echo.z, left);
  float lift = .044 * bend + .042 * pitch.x + .031 * finger + .017 * reflected;
  p.y += lift * (.32 + .68 * sin(2. * angle + .37 * movement.z)) + .096 * voiceRise;
  p.x += .082 * voice.z * (voice.y * v + .28 * voice.w) + .054 * phrase.z * coast + .05 * roots.x * swing;
  p.z += .13 * voice.z * (.48 + .49 * voice.y) * swing + .061 * phrase.x + .039 * phrase.w + .052 * bend;
  p.z += .091 * ensemble.z * coast + .054 * roots.y * sin(2. * angle) + .067 * ensemble.y * swing;
  p.xy = spin(.067 * movement.w + .062 * roots.z - .046 * ensemble.x) * p.xy;
  response +=
      (.43 - .21 * scenes.y) * pitch.y + .085 * bend + .071 * voice.z + .17 * mix(echo.y, echo.x, left);
}

// A register moves a pool of light along the existing fibres. Pitch
// and tilt are premultiplied by the measured pressure, including tails.
float flare(vec4 beam, vec3 at, float wide, float reach) {
  float light = beam.x;
  float y = (beam.y + .05 * beam.z) / (.013 + light);
  float turn = (beam.w + .54 * beam.z) / (.02 + light);
  float phase = at.y - .69 * y;
  return light * gauss(phase * wide) * (.10 + .90 * gauss((at.x - .42 * turn) * reach));
}
float localLight() {
  int part = int(g);
  float light = response;
  float crest = gauss(2.7 * (v - .43 * sin(time * .49 + 1.68 * g + tau * t)));
  light += scenes.x * sheen[part] * (.14 + 1.2 * crest);
  light += scenes.y * voice.z * (.21 + .16 * crest);
  if (scenes.z > 0.) {
    float reach = chord.z / (chord.x + .06);
    float bass = gauss(4.2 * (p.y + .32 - .19 * v)) * gauss(1.38 * (p.x + .49));
    float hit = flare(vec4(chord.x, chord.y - .33 * chord.z, chord.w, chord.z), p, 4.51, 2.42 - .49 * reach);
    float beat = .23 * wake[1].w + 1.11 * max(0., wake[0].w - wake[3].w);
    light += scenes.z * (beat * bass + 1.65 * hit * (.34 + .66 * crest));
  }
  if (scenes.w > 0. && part < 2) {
    vec4 beam = glint[part];
    light += scenes.w * flare(beam, p, 4.53, 1.46) * 1.67;
  }
  return light;
}

// A hollow shell. A change in bow colour lifts the lip while the
// interval across the answering phrase turns the interior in depth.
void meditate(float weight) {
  inputAt(0, weight, strings);
  // The inner rim gradually opens as the first phrase takes shape.
  float rest = 1. - call.x;
  float a = pi * v + .82 * k + .52 * rhythm.y + .13 * sin(.33 * time);
  float spread = .81 + .33 * cos(.34 * time) + .46 * call.y + .39 * rhythm.w;
  float f = 3. * a + .45 * sin(2. * a + .53 * t + .34 * sway) + .29 * time + .7 * call.z + .55 * tone.z +
            .5 * answer.z;
  float curl = .38 * sin(f + 1.17 * t + .37 * g) + .15 * cos(5. * a + .54 * k - 1.68 * t - .27 * time);
  float b = a + t * (2.84 + spread) + .64 * sin(2.98 * t + .37 * time) + .25 * rhythm.y;
  float edge = .063 * sin(7. * a + .43 * t + g + .31 * time);
  float r = .296 + .43 * t + (.63 + .13 * k) * sin(2.94 * t) + .47 * curl + .095 * melody.y;
  float y =
      -.73 + 1.41 * t + .33 * cos(4.68 * t + .64 * curl + .31 * k - .43 * time) + .61 * curl + .62 * edge;
  vec3 q = vec3(r * cos(b), y + .13 * k, r * sin(b));
  q.z += .21 * answer.w * sin(a + .48 * v) + .13 * tone.x * sin(3. * b);
  q.yz = spin(.84 + .37 * rest + .32 * rhythm.x + .25 * sin(breath * .49)) * q.yz;
  q.xz = spin(-.32 + .46 * rest + .42 * answer.x - .41 * cos(time * .52)) * q.xz;
  q.xy = spin(-.46 - .18 * rest + .33 * answer.y - .23 * tone.y + .24 * rhythm.z + .18 * sin(sway * .69)) * q.xy;
  q *= vec3(1.19, .91, .94);
  p += weight * q;
  float col = .57 * q.y + .31 * q.x - .38 * t - .21 * curl + .12 * rhythm.y - .19 * k + .29;
  float freq = .42 * answer.y + .27 * rhythm.y + .21 * call.y;
  vec3 sea = mix(vec3(.016, .51, .71), vec3(.039, .73, .43), cap(.51 + .81 * freq));
  vec3 day = mix(vec3(1.18, .55, .19), vec3(1.34, .92, .55), cap(.44 + .68 * rhythm.x));
  vec3 dye = mix(vec3(.018, .083, .26), sea, smoothstep(-.68, .045, col));
  tint += weight * mix(dye, day, smoothstep(.036, .52, col));
  energy += weight * (.75 + .29 * sq(sin(1.37 * g + .17))) * (.49 + .51 * h);
}

// An open ribbon of mist. The four crests move at different depths
// and get dimmer as the score settles.
void sleep(float weight) {
  inputAt(1, weight, quiet);
  float x = t * 2. - 1.;
  float arc = .4 * rhythm.y + .38 * call.z + .31 * answer.x;
  float a = (3.15 + .46 * answer.z) * x + .43 * v + .34 * k + arc;
  float s = a + .35 * sin(4. * x - .34 * breath + v * 2.4 + g);
  float c = sin(s - .35 * time + .27 * k + .64 * answer.x + .38 * tone.z);
  float fall = sin((4.2 + .88 * rhythm.x) * x - .57 * time + .44 * k - .49 * v + .53 * tone.x);
  float breadth = .23 + .14 * sin(3.85 * x + .83 * g + .61 * v + .44 * time + .61 * arc);
  vec3 q = vec3(x * 1.65, (.182 + .047 * answer.w) * k + .27 * c + .23 * fall + breadth * v,
                -.29 * k + .56 * cos(a + .66 * v) + .32 * v);
  float u = q.x - .18 * k - .24 * rhythm.x;
  float f = .89 * exp(-.73 * u * u);
  q.x += .17 * sin(q.z * 4. + .55 * time) * f;
  q.yz = spin(.43 * sin(1.92 * q.x + .81 * k + .35 * time) + .42 * tone.x - .28 * answer.y) * q.yz;
  q.xy = spin(-.08 + .13 * call.y + .18 * rhythm.w + .07 * sin(breath * .5)) * q.xy;
  q.z += .15 * answer.z * sin(3. * x + v) + .09 * tone.z;
  q.y += .13 * rhythm.z * cos(a) + .09 * melody.y - .08 * tone.y;
  q *= vec3(1.1, .92, .97);
  p += weight * q;
  float side = .48 * q.x + .37 * q.y - .15 * k + .19 * v;
  vec3 dye = mix(vec3(.115, .157, .51),
                 mix(vec3(.17, .38, .94), vec3(.21, .75, 1.13), cap(.66 + .38 * tone.x + .31 * answer.y)),
                 smoothstep(-.46, .27, .56 * q.y - .33 * v + .19 * q.z + .1 * tone.y));
  tint +=
      weight * mix(dye, mix(vec3(.36, .42, 1.), vec3(.97, .49, .83), cap(.51 + .4 * rhythm.x + .39 * tone.y)),
                   smoothstep(.14, .94, side));
  energy += weight * (.43 + .13 * cos(2.51 * g)) * h * (1. - .62 * tone.w);
}

// Two turns share a waist. The accent vectors of the two playing
// decks determine how far they separate and where they intersect.
void pulse(float weight) {
  inputAt(2, weight, pattern);
  float order = .53 * tone.x + .43 * tone.z + .36 * rhythm.w;
  float arc = .47 * answer.w + .29 * rhythm.z + .42 * tone.z;
  float a = pi * t * (2.62 + .18 * arc) + .23 * v + .44 * k + .24 * rhythm.y + .43 * order;
  a += .31 * call.z + .23 * style.z - .31 * base.y;
  float s = .97 * cos(a) + .135 * sin(a * 3. + .39 * time + .56 * rhythm.x + .6 * tone.y) +
            .24 * arc * sin(2. * a + .33 * time);
  float f =
      .48 * sin(2. * a + .49 * k + .28 * v - .33 * time + .71 * tone.y + .42 * rhythm.z + .59 * answer.z);

  vec3 q = vec3(s, f, .7 * sin(a)) + vec3(.13 * k - .13 * v, .15 * k + .21 * v, .16 * v);
  q.z += .14 * melody.y + .12 * melody.z + .14 * (style.w - style.y) * cos(a) + .13 * base.z * v;
  q.y += .23 * tone.w * sin(3. * a + .38 * v) + .12 * melody.x + .09 * style.x * cos(3. * a);
  q.xy = spin(-.26 + .53 * q.z + .17 * arc + .17 * sin(.37 * time + .6 * k)) * q.xy;
  q.xz = spin(.22 + .16 * sin(.44 * breath) + .23 * call.y) * q.xz;
  q.yz = spin(.53 + .34 * answer.y + .24 * sin(.31 * time) + .25 * tone.w + .12 * (base.w - base.x)) * q.yz;

  // A projected loop can flatten along a long chord. Bend the two
  // sides around different centres, following the rhythm of the bass
  // and answer. A change of harmonic direction can reverse the turn.
  float currentAngle = -.34 + .39 * arc + .47 * sin(.28 * time + order);
  vec2 axis = vec2(cos(currentAngle), sin(currentAngle));
  vec2 first = -.43 * axis + vec2(.09 * rhythm.w, .13 * tone.x);
  vec2 second = .59 * axis + vec2(.14 * answer.y, .09 * tone.z);
  float force = call.x * .88 * tanh(1.4 * answer.y + .46 * rhythm.x - .67 * tone.z - .31 * answer.x);
  vec2 d = q.xy - first;
  q.xy = first + spin(force * 1.31 / (1. + 2.47 * dot(d, d))) * d;
  d = q.xy - second;
  q.xy = second + spin(-force * 1.66 / (1. + 3.42 * dot(d, d))) * d;
  q.z += .16 * force * sin(2. * a + .39 * time + .49 * v);
  q.xy = spin(.33 + .27 * answer.x + .17 * sin(.28 * time)) * q.xy;
  q *= vec3(1.22, .94, .88);
  p += weight * q;
  float side = .21 * q.x + .26 * q.y + .22 * v + .33 * cos(1.68 * g) + .12 * rhythm.y + .29 * q.z +
               .21 * call.x * sin(a + .17 * k + .26 * time);
  float pigment = cap(.54 + .31 * rhythm.x + .36 * answer.y + .21 * style.z);
  vec3 dye = mix(vec3(.034, .076, .47), mix(vec3(.64, .065, .74), vec3(1.08, .067, .201), pigment),
                 smoothstep(-.46, .31, side));
  tint +=
      weight * mix(dye, mix(vec3(1.16, .39, .37), vec3(1.31, .76, .23), cap(.56 + tone.x - .21 * answer.x)),
                   smoothstep(.3, .91, side + .29 * q.z));
  energy += weight * (.58 + .17 * sin(2. * g - 1.)) * (.51 + .49 * h);
}

// Round the corners of a superellipse before folding it in depth.
vec2 facet(float a, float roundness) {
  vec2 d = vec2(cos(a), sin(a));
  vec2 f = d * d;
  f *= f;
  return d / pow(f.x * f.x + f.y * f.y, roundness * .125);
}
void neon(float weight) {
  inputAt(3, weight, fingers);
  float rest = 1. - call.x;
  float bearing = .42 * answer.y + .29 * call.w + .37 * rhythm.w;
  float a = pi * (t * (1.74 + .12 * answer.w) + .14 * k) + .26 * v + .34 * answer.x;
  float angle = a - .11 + .54 * rest + .18 * k + .25 * rhythm.y + .24 * sin(.27 * time);
  vec2 b = facet(angle, .78);
  float depth = .24 * k + .29 * v + .29 * sin(2.46 * a + .62 * v - .44 * time + .61 * call.z);
  float r = .72 + .19 * v + .064 * k + .085 * rhythm.x;
  vec3 q = vec3(b * r, depth);
  float twist = .84 - .22 * rest + .49 * cos(1.46 * angle - .34 * time + .43 * k) + .18 * call.y + .18 * rhythm.y;
  q.z += .113 * melody.y + .11 * melody.x + .21 * (tone.z - tone.x) * cos(angle);
  q.y += .15 * tone.y * sin(2. * a + v) + .09 * answer.w * cos(a) + .17 * rhythm.z * v;
  q.xz = spin(twist + .34 * (tone.x - tone.z) + .28 * answer.z) * q.xz;
  q.yz = spin(-.48 - .17 * rest + .32 * answer.y + .34 * sin(.39 * breath + .41 * k)) * q.yz;
  q.xy = spin(-.68 + .84 * rest + .33 * call.z + .11 * sin(.35 * breath) + .26 * bearing) * q.xy;
  q *= vec3(1.22, .93, .93);
  p += weight * q;
  vec3 sky = mix(vec3(.054, .37, 1.21), vec3(.074, .91, .75), cap(.52 + .44 * bearing));
  vec3 copper = mix(vec3(1.35, .46, .13), vec3(1.25, .87, .32), cap(.46 + .44 * rhythm.x + .27 * answer.x));
  vec3 dye = mix(vec3(.022, .1, .47), sky, smoothstep(-.49, .44, q.y - .35 * q.x + .23 * v + .14 * k));
  float gold = smoothstep(-.06, .56,
                          .15 * answer.y + .51 * q.x - .24 * q.y - .28 * v + .25 * cos(1.86 * g + time * .3));
  tint += weight * mix(dye, copper, gold);
  energy += weight * (.6 + .22 * sq(cos(1.63 * g))) * (.57 + .43 * h);
}

void handover() {
  // Let the arch open before it folds. Adjacent voices pass through
  // the shared centre at different depths, even on a quick retarget.
  if (scenes.x + scenes.y == 0. || scenes.x == 1. || scenes.y == 1.) return;
  float arch = 4. * scenes.x * (scenes.w + scenes.z);
  float sail = 4. * scenes.y * scenes.w;
  float unfurl = 4. * scenes.x * scenes.y;
  float a = tau * t + .53 * k + .53 * v + .23 * sin(.44 * breath);
  p.xy = spin(-.31 * arch - .08 * sail - .18 * unfurl) * p.xy;
  p.y += -.21 * arch * sin(a - .6 * v) + .29 * sail * cos(a);
  p.x += .17 * arch * cos(a + 1.) - .31 * sail * cos(.72 * a);
  p.z += (.24 * arch + .26 * sail) * sin(a + .8 * v);
  float turn = 1.24 * scenes.x * scenes.z;
  p.yz = spin(-turn) * p.yz;
  p.y += turn * cos(1.4 * a + v);
  p.xy += unfurl * vec2(.22 * cos(a - .44 * k), .31 * sin(a + .33 * v));
}

void corrugate() {
  float flute = sin(18. * v + 3.4 * t + .81 * g + 1.6 * sin(8.21 * t + .45 * time + v * 3.7));
  float ripple = sin(41. * v + 2.7 * sin(13.8 * t + 2.3 * v + .26 * sway) + .6 * g);
  float press = .029 * flute + .014 * ripple;
  p.y += press * (.27 + .64 * h);
  p.z += .039 * flute + .063 * sin(9. * v + 4.2 * t + .59 * time + g);
  p.x += .026 * flute * sin(6. * t + v * 4. + g);
  float depth = 1. / (1. - .103 * p.z);
  p.xy *= depth;
}

// Derivatives are in the two local directions before projection onto
// the final canvas. Keep both lobes broad at a cusp, where the tangent
// has no unique direction and an unbounded normal would flicker.
void illuminate() {
  vec3 du = dFdx(p) * mesh.x, dv = dFdy(p) * mesh.y;
  vec3 n = cross(du, dv);
  n *= inversesqrt(dot(n, n) + .07);
  vec3 u = du * inversesqrt(dot(du, du) + .036);
  float key = abs(dot(n, normalize(vec3(-.6, .76, .53))));
  float fill = abs(dot(n, normalize(vec3(.37, -.61, .87))));
  float along = dot(u, normalize(vec3(-.61, .46, 1.)));
  float crossLight = dot(u, normalize(vec3(.61, -.39, .58)));
  float gloss = gauss(along * 6.4 + .34 * sin(v * 4. + t * 2.));
  float sharp = gauss(crossLight * 10.3 - sin(v * 7.1 + t * 2.2));
  float rim = gauss(n.z * 5.6);
  float caustic = .099 + .41 * key * key + .17 * fill * fill + .51 * gloss + 1.09 * rim + .66 * sharp;
  float lamp = .56 + .44 * cos(2.9 * p.x + 2. * p.z + .89 * k + .51 * time);
  float focus = clamp(.92 + .75 * p.z, .23, 1.61);
  float fibre = .5 + .5 * sin(14.3 * v + 5.7 * t + .9 * g + 1.27 * sin(7.4 * t + 1.48 * v + .32 * time));
  float interior = .31 + .69 * sq(.5 + .5 * sin(2.86 * p.z - 5.6 * p.y + .37 * sway - .08 * g));
  float banded = 1.24 * sq(fibre) + .28 +
                 1.62 * pow(.5 + .5 * cos(49. * v + 1.23 * sin(7. * t + v * 6. + g) + .28 * sin(time)), 6.);
  float value = energy * caustic * focus * (.21 + 1.18 * lamp) * banded * interior;
  tint = mix(tint, vec3(.88, .94, 1.), .15 * gloss + .19 * rim + .22 * sharp);
  float accent = localLight();
  value += .40 * value * accent + (.25 * energy + .036) * max(0., accent);
  tint.rg *= vec2(1.) + vec2(.28, -.12) * hue;
  tint.gb *= vec2(1.) + vec2(.11, .29) * hue;
  tint = mix(tint, vec3(1., .94, .81), .091 * max(0., accent) / (.69 + max(0., accent)));
  guide = vec4(p, max(0., value));

  dyes = vec4(tint, .23 + .65 * gloss + .87 * sharp + .47 * rim);
}

void main() {
  vec2 coord = gl_FragCoord.xy - .5;
  g = floor(coord.y / (mesh.y + 1.));
  t = coord.x / mesh.x;
  v = mod(coord.y, mesh.y + 1.) * 2. / mesh.y - 1.;
  k = g - 1.5;
  h = sin(t * pi);
  time = 1.65 * flow.x + .39 * movement.x + .21 * flow.y;
  sway = 1.31 * movement.y + .36 * flow.y;
  breath = 1.42 * movement.z + .49 * movement.x;
  voice = parts[int(g)];
  if (scenes.x > 0.) meditate(scenes.x);
  if (scenes.y > 0.) sleep(scenes.y);
  if (scenes.z > 0.) pulse(scenes.z);
  if (scenes.w > 0.) neon(scenes.w);
  handover();
  // Frame the slow contour before a travelling attack displaces it.
  // A nearby pluck must never cause the entire camera to breathe.
  composition = p.xy / (1. - .103 * p.z);
  articulation();
  corrugate();
  illuminate();
}`
