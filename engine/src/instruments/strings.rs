//! Sustained desks. A pitched partial has a centre and two independently
//! moving quadrature envelopes. These vary the extent of the partial around
//! its centre without ever mixing a noise source into the output.
//! Preserve a player through a change of chord when its actual pitch remains.
use crate::{
    acoustic::Touch,
    synth::{Frame, Note, Random, Wave, pole},
};
const CONTROL: u32 = 64;
const BANDS: usize = 16;
const SEATS: usize = 3;
const TAILS: usize = 3;
const TAPS: usize = SEATS * (1 + TAILS);

// A damped, slightly rising contact resonance. Its centre is always
// a harmonic of this exact string. No separate note, noise or sample.
// The shape borrows the rising impulse from Drioli & Rocchesso (2009).
#[derive(Default, Clone, Copy)]
struct Ripple {
    rng: Random,
    root: f32,
    position: u32,
    speed: f32,
    bend: f32,
    relax: f32,
    weight: Frame,
    height: f32,
    attack: f32,
    fade: f32,
    time: u32,
    length: u32,
    left: u32,
    remaining: u8,
}
impl Ripple {
    fn start(root: f32, seed: u32, w: &Wave) -> Self {
        let mut rng = Random::new(seed);
        Self {
            root,
            left: (w.rate * (1.12 + 3.48 * rng.unit())) as u32,
            rng,
            ..Default::default()
        }
    }
    fn contact(&mut self, w: &Wave, amount: f32, night: f32, motion: f32) {
        let r = &mut self.rng;
        if self.remaining == 0 {
            // A short cluster, then a pause on the scale of a breath.
            self.remaining = r.choose(&[1, 1, 1, 2, 2, 3, 4]);
        }
        let harmonic = r
            .choose(&[2.0_f32, 2., 2., 3., 3., 4., 4., 5., 6.])
            .min(((2260. - 840. * night) / self.root).floor().max(1.));
        let f = self.root * harmonic * (1. + 0.0037 * r.signed());
        self.speed = w.delta(f) as f32;
        self.bend = (0.009 + 0.029 * r.unit()) * (1. - 0.73 * night);
        let life = (0.053 + 0.118 * r.unit() + 0.221 * night) * (1020. / f).clamp(0.52, 1.55);
        self.relax = crate::synth::decay(life * 0.71, w.rate);
        self.fade = crate::synth::decay(life, w.rate);
        self.length = (w.rate * life * 4.75) as u32;
        self.time = 0;
        self.height =
            amount * (0.29 + 0.35 * r.unit()) * (0.61 + 0.33 * motion) * (1. - 0.42 * night);
        self.attack = 1. / (w.rate * life * (0.78 + 0.52 * night));
        self.position = r.next();
        let pan = 0.85 * r.signed();
        self.weight = [(1. - pan).sqrt(), (1. + pan).sqrt()];
        self.remaining -= 1;
        self.left = if self.remaining > 0 {
            self.length + ((0.012 + r.unit() * 0.109) * w.rate) as u32
        } else {
            ((2.14 + 3.53 * r.unit() + night * 2.9) * w.rate) as u32
        };
        // Do not restart a ringing contact. Let its tail become inaudible.
        self.left = self.left.max(self.length);
    }
    #[inline(always)]
    fn tick(&mut self, w: &Wave, out: &mut Frame) {
        if self.left > 0 {
            self.left -= 1;
        }
        if self.time >= self.length {
            return;
        }
        let t = (self.time as f32 * self.attack).min(1.);
        let rise = t * t * (3. - 2. * t);
        self.position = self
            .position
            .wrapping_add((self.speed * (1. - self.bend)) as u32);
        let energy = self.height * rise * ((self.length - self.time) as f32 / 128.).min(1.);
        let a = w.sin(self.position);
        let color = a + 0.55 * w.sin(self.position.wrapping_mul(2)) * self.bend * 12.;
        out[0] += self.weight[0] * energy * color;
        out[1] += self.weight[1] * energy * color;
        self.time += 1;
        self.height *= self.fade;
        self.bend *= self.relax;
    }
}

#[derive(Clone, Copy, Default)]
struct Band {
    phase: u32,
    freq: f32,
    speed: u32,
    diffuse: [f32; 4],
    next: [f32; 4],
    time: f32,
    width: f32,
    advance: f32,
    body: f32,
    tilt: f32,
    goal: f32,
    spread: f32,
    presence: f32,
    centre: f32,
    amp: [f32; 4],
    slope: [f32; 4],
}
impl Band {
    fn cloud(r: &mut Random) -> [f32; 4] {
        // Preserve some common motion between the two halves of the desk.
        let mid = [r.signed(), r.signed()];
        std::array::from_fn(|i| 0.73 * mid[i % 2] + 0.6834 * r.signed())
    }
    fn new(w: &Wave, r: &mut Random, f: f32, k: usize, night: f32, timbre: f32) -> Self {
        let h = (k + 1) as f32;
        let hz = f * h;
        let formant = |centre: f32, span: f32| 1. / (1. + ((hz - centre) / span).powi(2));
        // The broad radiation peak stays roughly fixed while notes change.
        // A second, thinner formant emerges only as a desk leans into the bow.
        let low = formant(345. - 108. * night + 52. * timbre, 155. + 75. * night);
        let upper = formant(1040. + 270. * timbre, 330.);
        let shimmer = formant(1780. - 210. * timbre, 490.);
        let pressure = if k == 0 {
            1.
        } else {
            (0.94 + 0.18 * r.signed()) / h.powf(0.88)
        };
        let corner = 980. + 1340. * timbre - 212. * night;
        let shade = 1. / (1. + (hz / corner.max(510.)).powi(4)).sqrt();
        // At the bridge, a little pressure excites the upper modes of
        // this exact string. Keep a guard below the Nyquist frequency.
        let limit = ((0.43 * w.rate - hz) / (0.09 * w.rate)).clamp(0., 1.);
        let energy = pressure * shade * limit;
        let grain = (0.105 + 0.37 * timbre) * (1. - 0.52 * night) * formant(2730., 1230.);
        let body =
            (0.18 + (1.25 - 0.28 * night) * low + (0.067 + 0.26 * night) * upper + grain) * energy;
        let presence =
            energy * (0.044 + 0.24 * upper + 0.31 * shimmer + 1.27 * grain) * (1. - 0.48 * night);
        let centre = (0.28 + 0.045 * night + 0.11 * timbre) / (1. + 0.18 * k as f32);
        let freq = w.delta(hz * (1. + r.signed() * 0.0017)) as f32;
        let width = CONTROL as f32 / w.rate * (2.18 + 1.19 * night + hz * (0.019 + 0.006 * night));
        Self {
            phase: r.next(),
            freq,
            speed: freq as u32,
            body,
            tilt: 1.,
            goal: 1.,
            spread: 1.,
            presence,
            centre,
            width,
            diffuse: Self::cloud(r),
            next: Self::cloud(r),
            time: r.unit(),
            advance: width,
            ..Default::default()
        }
    }
    #[inline]
    fn shape(&mut self, r: &mut Random, drift: f32, opening: f32, morph: f32, step: f32) {
        self.time += self.advance;
        if self.time >= 1. {
            self.time -= 1.;
            self.diffuse = self.next;
            self.next = Self::cloud(r);
            self.advance = (self.width * self.spread * (0.79 + 0.49 * r.unit())).min(0.94);
        }
        self.speed = (self.freq * drift) as u32;
        let t = self.time * self.time * (3. - 2. * self.time);
        self.tilt += morph * (self.goal - self.tilt);
        let energy = (self.body + self.presence * opening) * self.tilt;
        let a = energy * (1. - self.centre * 0.48);
        for j in 0..4 {
            let x = self.diffuse[j] + (self.next[j] - self.diffuse[j]) * t;
            let coherent = if j % 2 == 0 { energy * self.centre } else { 0. };
            self.slope[j] = (a * x + coherent - self.amp[j]) * step;
        }
    }
    #[inline(always)]
    fn tick(&mut self, w: &Wave, sum: &mut Frame) {
        self.phase = self.phase.wrapping_add(self.speed);
        let x = w.sin(self.phase);
        let y = w.sin(self.phase.wrapping_add(0x40000000));
        for (a, d) in self.amp.iter_mut().zip(self.slope) {
            *a += d;
        }
        sum[0] += x * self.amp[0] + y * self.amp[1];
        sum[1] += x * self.amp[2] + y * self.amp[3];
    }
}

#[derive(Clone, Copy, Default)]
struct Desk {
    bands: [Band; BANDS],
    rng: Random,
    pitch: i32,
    wait: u32,
    until: u32,
    alive: bool,
    ripple: Ripple,
    amount: f32,
    attack: f32,
    release: f32,
    pan: Frame,
    target: f32,
    amplitude: f32,
    level: f32,
    slope: f32,
    arm: u32,
    pressure: u32,
    pitch_phase: u32,
    rate: u32,
    sway: u32,
    push: u32,
    night: f32,
    tilt: f32,
    stroke: Stroke,
    morph: f32,
    partial_step: f32,
}

// The bow travels faster under pressure, eases into a reversal and
// takes up the string again. Each desk has its own length of stroke.
// A common tone crosses the bar with the same arm and left hand.
#[derive(Clone, Copy, Default)]
struct Stroke {
    path: f32,
    speed: f32,
    direction: f32,
    vibrato: u32,
    finger: u32,
    force: f32,
    target: f32,
}
impl Stroke {
    fn new(w: &Wave, r: &mut Random, night: f32, velocity: f32) -> Self {
        Self {
            speed: CONTROL as f32 / (w.rate * (3.2 + 1.9 * r.unit() + 2.3 * night)),
            direction: 1.,
            finger: w.delta(4.48 + 1.13 * r.unit()).wrapping_mul(CONTROL),
            vibrato: r.next(),
            target: velocity,
            ..Default::default()
        }
    }
    fn advance(&mut self, w: &Wave, p: f32, q: f32) -> (f32, f32, f32) {
        self.force += 12. * self.speed * (self.target - self.force);
        self.path += self.speed * (0.69 + 0.86 * self.force + 0.14 * p + 0.09 * q);
        if self.path >= 1. {
            self.path -= 1.;
            self.direction = -self.direction;
        }
        let travel = self.path.min(1. - self.path);
        let t = (travel * 9.).min(1.);
        let contact = t * t * (3. - 2. * t);
        let lean = self.direction * (0.5 - self.path);
        self.vibrato = self
            .vibrato
            .wrapping_add((self.finger as f32 * (1. + 0.045 * p + 0.037 * q)) as u32);
        let vibrato = w.sin(self.vibrato) * self.force * contact;
        (contact, lean, vibrato)
    }
}
impl Desk {
    // Coherent partials morph over seconds. Keep the pitch, phase,
    // person and bow position of every common tone on the next chord.
    fn colour(&mut self, texture: usize, voice: crate::timbre::Colour, fresh: bool, w: &Wave) {
        // Smooth only the wide string choir under full night damping.
        // Leave the arm, pitch and random trajectories on their own clocks.
        let choir = voice.family == 4 && self.night == 1.;
        let rate = w.rate / CONTROL as f32;
        let cutoff = 6.7;
        self.partial_step = if choir { pole(cutoff, rate) } else { 1. } / CONTROL as f32;
        let span = rate / (std::f32::consts::TAU * cutoff);
        let mut energy = 0.;
        for (i, b) in self.bands.iter_mut().enumerate() {
            let f = self.ripple.root * (i + 1) as f32;
            let resonance = |centre: f32, width: f32| 1. / (1. + ((f - centre) / width).powi(2));
            let (gain, spread) = match texture {
                0 => (
                    0.5 + 0.74 * resonance(241., 192.) + 0.35 * resonance(660., 137.),
                    0.81,
                ),
                1 => (
                    0.68 + 1.46 * resonance(870., 360.) + 2.42 * resonance(2090., 770.),
                    0.63,
                ),
                2 => (
                    0.50 + 1.65 * resonance(528., 159.) + 2.12 * resonance(1240., 360.),
                    1.48,
                ),
                3 => (
                    0.77 + 0.62 * resonance(315., 290.) + 1.96 * resonance(1680., 440.),
                    1.19,
                ),
                _ => (1., 1.),
            };
            // Each sustained register has a different balance of octave,
            // twelfth and body. Change these slowly, on the same string.
            let (register, breath) = match texture {
                0 => (0.83 + 0.85 * resonance(555., 184.), 0.82),
                1 => (0.52 + 1.41 * resonance(865., 410.), 0.62),
                2 => (0.89 + 0.59 * resonance(448., 216.), 0.66),
                _ => (0.75 + 0.98 * resonance(1150., 383.), 0.98),
            };
            let gain = gain * (1. + self.night * (register - 1.));
            // A fixed length, bow position and body for the entire piece.
            // Change the balance of the partials without changing pitch.
            let h = (i + 1) as f32;
            let shoulder = (std::f32::consts::PI * h * (0.21 + 0.15 * voice.point))
                .sin()
                .abs();
            let even = (i % 2) as f32;
            let (radiation, ensemble) = match voice.family {
                // Dark folded felt, two bow positions, stopped cylindrical
                // tube, wide string choir, bridge damping and open reed.
                1 => (
                    0.47 + 1.22 * resonance(295., 151.) + 0.42 * resonance(594., 127.),
                    0.54,
                ),
                2 => (0.67 + 1.31 * resonance(862., 230.) + 0.56 * even, 0.79),
                3 => (1.22 - 0.97 * even + 1.08 * resonance(755., 148.), 0.36),
                4 => (
                    0.80 + 0.67 * resonance(471., 234.) + 1.47 * resonance(1217., 318.),
                    1.31,
                ),
                5 => (0.57 + 1.74 * resonance(514., 141.) + 0.72 * even, 0.51),
                6 => (
                    0.92 - 0.49 * even
                        + 1.74 * resonance(945., 262.)
                        + 1.71 * resonance(1855., 370.),
                    0.96,
                ),
                _ => (1., 1.),
            };
            let contact = if voice.family == 0 {
                1.
            } else {
                0.55 + 0.78 * shoulder
            };
            let gain = gain * radiation * contact * (1. + 0.53 * voice.brightness * (1. - 1. / h));
            // Only Sleep uses full night damping. Let the open reed keep
            // its fundamental when the register and body peaks coincide.
            // Apply the tilt before balancing the energy of the whole note.
            let gain = if voice.family == 6 && self.night == 1. {
                gain * (1. / (1. + 0.38 * i as f32))
            } else {
                gain
            };
            b.goal = gain;
            b.spread = spread * (1. + self.night * (breath - 1.)) * ensemble;
            // A small section has a firmer centre and slower beating.
            let width = (0.84 - 0.34 * ensemble + 0.13 * voice.edge) / (1. + i as f32 * 0.13);
            b.centre = width.clamp(0.16, 0.79);
            let mut power = (gain * (b.body + 0.5 * b.presence)).powi(2);
            if choir {
                // Estimate the fraction lost to smoothing before balancing
                // the note. Only the diffuse part loses energy. Two uniform
                // quadratures with cubic interpolation give about 52/105.
                let diffuse = (52. / 105.) * (1. - 0.48 * b.centre).powi(2);
                // Fit to interpolated noise at q cloud changes per time constant.
                let q = b.width * b.spread * span;
                let lost = 4.7 * q * q / (1. + 3. * q + 4.7 * q * q);
                power *= 1. - lost * diffuse / (b.centre * b.centre + diffuse);
            }
            energy += power;
        }
        let scale = 1. / energy.sqrt().max(0.08);
        for b in &mut self.bands {
            b.goal *= scale;
            if fresh {
                b.tilt = b.goal;
            }
        }
    }
    fn play(
        w: &Wave,
        n: &Note,
        touch: (Touch, crate::timbre::Colour),
        mut r: Random,
        night: f32,
        amount: f32,
        texture: usize,
    ) -> Self {
        let (touch, voice) = touch;
        let root = n.hz(&mut r);
        let mut separate = r;
        let hard = n.hardness(touch);
        let tint = (0.57 * n.tone + 0.43 * touch.metal).clamp(0., 1.);
        let mut bands = std::array::from_fn(|i| Band::new(w, &mut r, root, i, night, tint));
        // Use the same measured body response as the individual bowed
        // instruments. The quiet end and the moving bow share an oscillator.
        let body = crate::acoustic::resonance::bow_curve(n.midi >= 57, n.midi, tint, 2);
        let drawn = crate::acoustic::resonance::bow_curve(n.midi >= 57, n.midi, 0.78, 1);
        for (i, b) in bands.iter_mut().enumerate() {
            let hz = root * (i + 1) as f32;
            let cutoff = 2250. - 925. * night;
            let support = (1. - 0.45 * night) / (1. + (hz / cutoff).powi(4)).sqrt();
            b.body = 0.60 * b.body + support * body[i];
            b.presence = 0.72 * b.presence + support * (drawn[i] - 0.56 * body[i]);
        }
        let rate = w.rate / CONTROL as f32;
        let mut desk = Self {
            bands,
            morph: pole(0.103, rate),
            pitch: n.midi,
            alive: true,
            amount,
            ripple: Ripple::start(
                root,
                Random::at(n.midi as u32, separate.next(), 0x37ad).next(),
                w,
            ),
            night,
            tilt: tint,
            wait: (n.delay * w.rate) as u32,
            target: n.gain,
            pan: n.stereo().map(|x| x / n.gain),
            attack: pole(
                0.159 / (n.rise * (1.24 - 0.68 * hard) * (1. + 0.47 * voice.rise)),
                rate,
            ),
            release: pole(0.159 / (n.fall * (0.57 + 0.65 * touch.sustain)), rate),
            arm: r.next(),
            pressure: r.next(),
            pitch_phase: r.next(),
            rate: w.delta(0.042 + 0.065 * r.unit()).wrapping_mul(CONTROL),
            sway: w.delta(0.061 + 0.108 * r.unit()).wrapping_mul(CONTROL),
            push: w.delta(0.21 + 0.46 * r.unit()).wrapping_mul(CONTROL),
            stroke: Stroke::new(w, &mut separate, night, n.velocity),
            rng: r,
            ..Default::default()
        };
        desk.colour(texture, voice, true, w);
        desk
    }
    #[inline]
    fn tick(&mut self, w: &Wave, gesture: f32, out: &mut Frame) {
        if self.wait != 0 {
            self.wait -= 1;
            return;
        }
        if self.until == 0 {
            self.arm = self.arm.wrapping_add(self.rate);
            self.pressure = self.pressure.wrapping_add(self.sway);
            self.pitch_phase = self.pitch_phase.wrapping_add(self.push);
            let p = w.sin(self.arm);
            let q = w.sin(self.pressure);
            let (contact, lean, vibrato) = self.stroke.advance(w, p, q);
            let drift = 1.
                + 0.0047 * (1. - 0.73 * self.night) * vibrato
                + (0.0016 + 0.0021 * self.night)
                    * (0.71 * p + 0.46 * q + 0.33 * w.sin(self.pitch_phase));
            let opening = (0.09
                + 0.46 * self.tilt
                + 0.21 * p
                + 0.14 * q
                + 0.14 * gesture
                + 0.47 * self.stroke.force
                + 0.28 * lean
                - 0.40 * (1. - contact))
                .clamp(0., 1.);
            if self.alive && self.amount > 0. && self.ripple.left == 0 {
                self.ripple.contact(w, self.amount, self.night, opening);
            }
            for b in &mut self.bands {
                b.shape(&mut self.rng, drift, opening, self.morph, self.partial_step);
            }
            self.amplitude += (self.target - self.amplitude)
                * if self.alive {
                    self.attack
                } else {
                    self.release
                };
            let depth =
                (0.19 * p + 0.12 * q + 0.23 * gesture + 0.28 * lean) * (1. - self.night * 0.14);
            let next = self.amplitude
                * (0.81 + depth)
                * (0.71 + 0.29 * contact)
                * (0.79 + 0.31 * self.night);
            self.slope = (next - self.level) * (1. / CONTROL as f32);
            self.until = CONTROL;
        }
        self.until -= 1;
        self.level += self.slope;
        let mut sum = [0.; 2];
        for b in &mut self.bands {
            b.tick(w, &mut sum);
        }
        self.ripple.tick(w, &mut sum);
        for j in 0..2 {
            out[j] += sum[j] * self.pan[j] * self.level;
        }
    }
}
pub(super) struct Strings {
    pub voice: crate::timbre::Colour,
    desks: Box<[Desk]>,
    rng: Random,
    size: usize,
}
impl Strings {
    pub fn new(seed: u32) -> Self {
        Self {
            desks: vec![Desk::default(); TAPS].into_boxed_slice(),
            voice: Default::default(),
            rng: Random::new(seed ^ 0x0a9d9b70),
            size: 0,
        }
    }
    pub fn change(
        &mut self,
        notes: &[Note],
        touch: Touch,
        night: f32,
        amount: f32,
        texture: usize,
        w: &Wave,
    ) {
        for v in &mut self.desks[..self.size] {
            if v.alive && !notes.iter().any(|n| n.midi == v.pitch) {
                v.alive = false;
                v.target = 0.;
                // A neighbouring new desk needs the old body to settle
                // faster. Other voices keep the ordinary bow release.
                if notes.iter().any(|n| n.midi.abs_diff(v.pitch) == 1) {
                    v.release = v.release.max(pole(0.159 / 0.21, w.rate / CONTROL as f32));
                }
                if v.wait > 0 {
                    v.wait = 0;
                }
            }
        }
        for n in notes {
            if let Some(v) = self.desks[..self.size]
                .iter_mut()
                .find(|v| v.alive && v.pitch == n.midi)
            {
                v.target = n.gain;
                v.stroke.target = n.velocity;
                v.amount = amount;
                v.colour(texture, self.voice, false, w);
                v.tilt = 0.57 * n.tone + 0.43 * touch.metal;
                continue;
            }
            debug_assert!(n.gain > 0.);
            let k = if self.size == TAPS {
                self.desks
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| !v.alive)
                    .min_by(|a, b| a.1.amplitude.total_cmp(&b.1.amplitude))
                    .unwrap()
                    .0
            } else {
                self.size += 1;
                self.size - 1
            };
            self.desks[k] = Desk::play(
                w,
                n,
                (touch, self.voice),
                Random::new(self.rng.next()),
                night,
                amount,
                texture,
            );
        }
    }
    pub fn prune(&mut self) {
        let mut j = 0;
        while j < self.size {
            if !self.desks[j].alive && self.desks[j].amplitude < 0.000003 {
                self.size -= 1;
                self.desks[j] = self.desks[self.size];
            } else {
                j += 1;
            }
        }
    }
    #[inline]
    pub fn tick(&mut self, w: &Wave, gesture: f32, gain: f32, out: &mut Frame) {
        let mut y = [0.; 2];
        for v in &mut self.desks[..self.size] {
            v.tick(w, gesture, &mut y);
        }
        for j in 0..2 {
            out[j] += y[j] * gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn notes(keys: [i32; 3]) -> [Note; 3] {
        keys.map(|midi| Note {
            gate: None,
            midi,
            colour: crate::synth::Colour::Air,
            gain: 0.024,
            velocity: 0.45,
            rise: 0.72,
            fall: 0.98,
            delay: 0.,
            tone: 0.5,
            pan: 0.,
        })
    }
    #[test]
    fn a_sleeping_choir_can_hand_over_a_held_note_without_resetting_its_partials() {
        let w = Wave::new(48000.);
        let chord = notes([50, 60, 65]);
        for night in [0., 0.68, 1.] {
            let mut strings = Strings::new(1965791004);
            strings.voice.family = 4;
            strings.change(&chord, Touch::default(), night, 0., 2, &w);
            for _ in 0..12001 {
                strings.tick(&w, 0., 1., &mut [0.; 2]);
            }
            let before = strings.desks[1];
            assert_eq!(before.partial_step < 1. / CONTROL as f32, night == 1.);
            strings.voice.family = 6;
            strings.change(&notes([50, 60, 70]), Touch::default(), night, 0., 1, &w);
            let after = strings.desks[1];
            assert_eq!(after.partial_step, 1. / CONTROL as f32);
            assert_eq!(before.stroke.path, after.stroke.path);
            assert!(before.level > 0.);
            for (a, b) in before.bands.iter().zip(after.bands) {
                assert_eq!(a.phase, b.phase);
                assert_eq!(a.amp, b.amp);
            }
        }
    }

    #[test]
    fn the_arm_reverses_without_resetting_a_held_string() {
        let w = Wave::new(48000.);
        let mut rng = Random::new(73);
        let mut light = Stroke::new(&w, &mut rng, 0., 0.18);
        let mut firm = light;
        firm.target = 0.8;
        let mut previous = 0.;
        let mut changes = 0;
        for _ in 0..9000 {
            let direction = firm.direction;
            let (contact, _, _) = firm.advance(&w, 0., 0.);
            assert!((contact - previous).abs() < 0.012);
            if direction != firm.direction {
                assert!(contact < 0.001);
                changes += 1;
            }
            if changes == 1 {
                assert_eq!(light.direction, 1.);
                break;
            }
            light.advance(&w, 0., 0.);
            previous = contact;
        }
        assert_eq!(changes, 1);
    }

    #[test]
    fn common_tones_change_colour_without_resetting_and_every_desk_releases() {
        let w = Wave::new(48000.);
        let mut strings = Strings::new(74);
        strings.change(&notes([50, 58, 66]), Touch::default(), 0., 0.12, 1, &w);
        for _ in 0..12001 {
            strings.tick(&w, 0., 1., &mut [0.; 2]);
        }
        let held = strings.desks[1];
        assert_ne!(held.level, 0.);
        strings.change(&notes([52, 58, 68]), Touch::default(), 0., 0.74, 3, &w);
        let common = strings.desks[1];
        assert!(common.alive);
        assert_eq!(common.level, held.level);
        assert_eq!(common.stroke.path, held.stroke.path);
        for (b, a) in common.bands.iter().zip(held.bands) {
            assert_eq!(b.phase, a.phase);
            assert_eq!(b.tilt, a.tilt);
        }
        assert!(
            common
                .bands
                .iter()
                .zip(held.bands)
                .any(|(b, a)| (b.goal - a.goal).abs() > 0.05)
        );
        assert_eq!(strings.size, 5);
        assert_eq!(strings.desks.iter().filter(|d| d.alive).count(), 3);
        let mut has_colour = false;
        for i in 0..240000 {
            strings.tick(&w, 0., 1., &mut [0.; 2]);
            has_colour |= strings.desks[1].ripple.height > 0.;
            if i % 128 == 0 {
                strings.prune();
            }
        }
        assert!(has_colour);
        strings.change(&[], Touch::default(), 0., 0., 0, &w);
        for _ in 0..5200 {
            for _ in 0..128 {
                strings.tick(&w, 0., 1., &mut [0.; 2]);
            }
            strings.prune();
            if strings.size == 0 {
                break;
            }
        }
        assert_eq!(strings.size, 0);
        let mut out = [0.; 2];
        strings.tick(&w, 0., 1., &mut out);
        assert_eq!(out, [0.; 2]);
    }
}
