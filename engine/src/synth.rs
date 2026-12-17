use crate::acoustic::{Acoustic, Touch};
use crate::spectra::Spectra;
use crate::stage::{PLAYERS, Part, Tracks};
use std::f32::consts::TAU;

pub type Frame = [f32; 2];

#[derive(Clone, Copy, Default)]
pub struct Random(u32);
impl Random {
    pub fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x243f6a88 } else { seed })
    }
    /// A fresh stream for one musical player at one tick. Hash the
    /// address before starting xorshift to avoid overlapping subsequences.
    pub fn at(seed: u32, tick: u32, player: u32) -> Self {
        let mut n =
            seed.wrapping_add(tick.wrapping_mul(0x9e37_79b9)) ^ player.wrapping_mul(0x517c_c1b7);
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb_352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846c_a68b);
        Self::new(n ^ (n >> 16))
    }
    pub fn next(&mut self) -> u32 {
        let mut n = self.0;
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        self.0 = n;
        n
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16777216.0
    }
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
    pub fn choose<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.next() as usize % items.len()]
    }
}

pub fn decay(seconds: f32, rate: f32) -> f32 {
    (-1.0 / (rate * seconds)).exp()
}
pub fn pole(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz / rate).exp()
}

const TURN: f32 = 4294967296.0;
pub struct Wave {
    table: Box<[f32]>,
    spectra: Spectra,
    pub rate: f32,
}
impl Wave {
    pub fn new(rate: f32) -> Self {
        Self {
            spectra: Spectra::new(rate),
            table: (0..=4096).map(|k| (TAU * k as f32 / 4096.).sin()).collect(),
            rate,
        }
    }
    pub fn delta(&self, hz: f32) -> u32 {
        (hz * (TURN / self.rate)) as u32
    }
    #[inline(always)]
    pub fn sin(&self, p: u32) -> f32 {
        let k = (p >> 20) as usize;
        let t = (p & 0xfffff) as f32 * (1.0 / 1048576.0);
        self.table[k] + (self.table[k + 1] - self.table[k]) * t
    }
}

#[derive(Clone, Copy)]
pub enum Colour {
    Pipe,
    Air,
    Tine,
    String,
    Piano,
    Grand,
    Bass,
    // The physical mallet is auditioned by the isolated instrument
    // suite. The live Wood seat is a harp. Retain its public patch ID.
    #[cfg(test)]
    Wood,
    Harp = 8,
    Felt,
    // Instrument IDs 10..=46 are already used in the live score.
    Harmonium = 47,
}

impl Colour {
    pub fn part(self) -> crate::stage::Part {
        use crate::stage::Part;
        match self {
            Colour::Pipe => Part::Wind,
            Colour::Tine | Colour::Grand | Colour::Piano | Colour::Harmonium => Part::Keys,
            Colour::String => Part::Pluck,
            Colour::Bass => Part::Bass,
            #[cfg(test)]
            Colour::Wood => Part::Wood,
            Colour::Harp => Part::Wood,
            Colour::Air | Colour::Felt => Part::Bow,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Damper {
    pending: crate::release::DamperTime,
    /// Active frames until note-off. Delay is consumed before tick().
    remaining: u32,
    lift: f32,
    midi: i32,
    gain: f32,
    release: f32,
}
impl Damper {
    pub fn new(midi: i32) -> Self {
        Self {
            pending: Default::default(),
            remaining: 0,
            lift: 1.,
            midi,
            gain: 1.,
            release: 1.,
        }
    }
    pub fn for_note(n: &Note, rate: f32, release: f32) -> Self {
        let mut damper = Self::new(n.midi);
        if let Some(timer) = n.gate {
            damper.remaining = (timer.seconds * rate).round().max(1.) as u32;
            damper.lift = decay(release, rate);
        }
        damper
    }
    pub fn yield_to(&mut self, attack: crate::release::Onset, rate: f32) -> u32 {
        let Some(tau) = attack.against(self.midi) else {
            return 0;
        };
        self.schedule(attack.delay, tau, rate)
    }
    pub fn schedule(&mut self, delay: f32, tau: f32, rate: f32) -> u32 {
        let cut = decay(tau, rate);
        let wait = crate::release::Onset::note(self.midi, delay).after(rate);
        u32::from(self.release > cut && self.pending.schedule(wait, cut))
    }
    pub fn level(&self) -> f32 {
        self.gain
    }
    pub fn done(&self) -> bool {
        self.gain < 0.0001
    }
    pub fn retain(&mut self, mask: u16, mul: f32) {
        if crate::harmony::bit(self.midi) & mask == 0 {
            self.release = self.release.min(mul);
        }
    }
    #[inline(always)]
    pub fn tick(&mut self) -> f32 {
        self.pending.apply(&mut self.release);
        self.gain *= self.release;
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.release = self.release.min(self.lift);
            }
        }
        self.gain
    }
}

#[derive(Clone, Copy)]
pub struct Note {
    pub gate: Option<crate::rhythm::Gate>,
    pub midi: i32,
    /// Physical speed/pressure, independent of microphone level.
    pub velocity: f32,
    pub colour: Colour,
    pub gain: f32,
    pub pan: f32,
    pub rise: f32,
    pub fall: f32,
    pub tone: f32,
    pub delay: f32,
}

impl Note {
    pub fn hardness(&self, t: Touch) -> f32 {
        (0.43 * self.velocity + 0.37 * t.strike + 0.20 * self.tone).clamp(0., 1.)
    }

    pub fn hz(&self, r: &mut Random) -> f32 {
        440.0 * 2.0_f32.powf((self.midi as f32 - 69.0 + 0.017 * r.signed()) / 12.0)
    }
    pub fn stereo(&self) -> Frame {
        let p = self.pan.clamp(-0.94, 0.94);
        [self.gain * (1. - p).sqrt(), self.gain * (1. + p).sqrt()]
    }
}

// The fastest pressure perturbation is below 80 Hz. Recompute the bow
// controls every 16 samples, then interpolate linearly at the audio rate.
const GROUP: u32 = 16;
const STEP: f32 = 1. / GROUP as f32;
#[derive(Clone, Copy, Default)]
struct Articulation {
    step: f32,
    opening: f32,
    pressure: f32,
    edge: f32,
    body: f32,
}
impl Articulation {
    fn towards(self, next: Self) -> Self {
        Self {
            step: (next.step - self.step) * STEP,
            opening: (next.opening - self.opening) * STEP,
            pressure: (next.pressure - self.pressure) * STEP,
            edge: (next.edge - self.edge) * STEP,
            body: (next.body - self.body) * STEP,
        }
    }
    #[inline(always)]
    fn advance(&mut self, slope: Self) {
        self.step += slope.step;
        self.opening += slope.opening;
        self.pressure += slope.pressure;
        self.edge += slope.edge;
        self.body += slope.body;
    }
}
// Four players share the pitch centre and the phrase. Bow changes,
// intonation, vibrato and position vary independently. There is no
// free-running excitation, even under a very long release.
#[derive(Clone, Copy, Default)]
struct Player {
    phase: u32,
    frequency: f32,
    arm: u32,
    speed: u32,
    finger: u32,
    vibrato: u32,
    weight: f32,
    speed_error: f32,
    lag: f32,
    enter: f32,
    onset: f32,
    ease: f32,
    angle: u32,
    reverse: u32,
    position: f32,
    glide: f32,
    friction: f32,
    texture: u32,
    grain: u32,
    tilt: u32,
    grain2: u32,
    push: f32,
    partial: [f32; 2],
    win: [f32; 2],
    lift: f32,
    height: f32,
    norm: f32,
    control: Articulation,
    varying: Articulation,
    slip: Random,
    pitch_drift: f32,
    next_drift: f32,
    weight_drift: f32,
    next_weight: f32,
    rough: f32,
    release: f32,
}
impl Player {
    fn new(n: &Note, hz: f32, w: &Wave, r: &mut Random, i: usize) -> Self {
        let bright = matches!(n.colour, Colour::Air);
        let offset = [-0.0037, 0.0006, 0.0036, -0.0007][i] + 0.0019 * r.signed();
        let rate = 4.1 + r.unit() * 1.5;
        let reach = if bright { 1.06 } else { 0.87 };
        let glide = if bright { 0.0053 } else { 0.0031 } * (0.81 + 0.23 * r.signed());
        Self {
            phase: r.next(),
            frequency: w.delta(hz * (1. + offset * reach)) as f32,
            arm: r.next(),
            speed: w.delta(0.092 + 0.173 * r.unit()),
            finger: r.next(),
            vibrato: w.delta(rate),
            weight: 0.84 + 0.33 * r.unit(),
            speed_error: reach * (0.0027 + 0.0032 * r.unit()),
            lag: 1.,
            enter: decay(0.026 + 0.093 * r.unit(), w.rate * STEP),
            onset: 1.,
            ease: decay(0.19 + r.unit() * 0.25, w.rate * STEP),
            angle: r.next(),
            reverse: w.delta(0.12 + r.unit() * 0.16),
            position: r.signed() * 0.097,
            glide,
            friction: 0.25 + 0.37 * r.unit(),
            texture: r.next(),
            grain: w.delta(12.8 + 8.1 * r.unit()),
            tilt: r.next(),
            grain2: w.delta(4.4 + 9.3 * r.unit()),
            push: 0.00085 + 0.0021 * r.unit(),
            partial: [0.; 2],
            win: [0.; 2],
            lift: pole(540. + 880. * r.unit(), w.rate),
            height: pole(1720. + 2130. * r.unit(), w.rate),
            norm: 0.92 + 0.31 * r.unit(),
            control: Articulation {
                step: w.delta(hz) as f32,
                ..Default::default()
            },
            varying: Default::default(),
            slip: Random::new(r.0 ^ 0x755c1379),
            pitch_drift: 0.,
            next_drift: 0.,
            weight_drift: 0.,
            next_weight: 0.,
            release: 0.,
            rough: if bright { 0.0091 } else { 0.0071 },
        }
    }
    fn update(&mut self, w: &Wave, bend: f32, pressure: f32) {
        self.arm = self.arm.wrapping_add(self.speed.wrapping_mul(GROUP));
        self.finger = self.finger.wrapping_add(self.vibrato.wrapping_mul(GROUP));
        let travel = w.sin(self.arm);
        let wrist = w.sin(self.arm.wrapping_mul(3).wrapping_add(0x3a910000));
        self.onset *= self.ease;
        self.angle = self.angle.wrapping_add(self.reverse.wrapping_mul(GROUP));
        let speed = w.sin(self.angle).abs();
        let change = 1. / (1. + 150. * speed * speed);
        let flex = w.sin(self.finger) * (0.62 + 0.39 * travel) * (1. - self.onset);
        // Rosin changes the point of release from one stick-slip cycle
        // to the next. Neither pressure disturbance enters the mix.
        self.texture = self.texture.wrapping_add(self.grain.wrapping_mul(GROUP));
        self.tilt = self.tilt.wrapping_add(self.grain2.wrapping_mul(GROUP));
        let rosin = w.sin(self.texture) * w.sin(self.tilt);
        let scrape = w.sin(self.texture.wrapping_mul(3).wrapping_add(self.tilt));
        let jitter = (0.74 * rosin + 0.26 * scrape) * (1. + change * 1.63 + self.onset * 0.44);
        let slide = self.speed_error
            * (0.63 * travel + flex + 0.26 * wrist + 0.31 * bend + 0.39 * change)
            - self.glide * self.lag
            + jitter * self.push;

        self.lag *= self.enter;
        let shape = (0.21 + pressure * 0.76 + 0.18 * travel + 0.11 * wrist + self.position
            - 0.24 * change)
            .clamp(0., 1.)
            * (1. - self.onset);
        let contact = self.weight
            * (0.91 + 0.23 * travel + 0.17 * wrist)
            * (1. - self.lag)
            * (1. - change * self.friction);
        let flex = 0.19 * travel + 0.12 * wrist + 0.089 * jitter;
        self.varying = self.control.towards(Articulation {
            step: self.frequency * (1. + slide),
            opening: (shape + 0.068 * jitter).clamp(0., 1.),
            pressure: contact * (1. + 0.039 * jitter),
            edge: self.norm + flex + 0.22 * change,
            body: 0.16 - flex,
        });
    }
    #[inline(always)]
    fn step(&mut self, w: &Wave, table: usize) -> f32 {
        self.control.advance(self.varying);
        let settings = self.control;
        // The bow reacquires the string once per period. Disturb the
        // release time and force, never mix the random values as audio.
        // Interpolation keeps the waveform continuous between periods.
        let previous = self.phase;
        self.phase = self.phase.wrapping_add(settings.step as u32);
        self.release = 0.;
        if self.phase < previous {
            self.release =
                (0.39 + 0.88 * self.onset) * self.slip.signed() * (0.53 + 0.64 * settings.pressure);

            self.pitch_drift = self.next_drift;
            self.weight_drift = self.next_weight;
            let load = self.rough * (1. + 0.71 * self.onset);
            self.next_drift = load * self.slip.signed();
            self.next_weight = load * 4.5 * self.slip.signed();
        }
        let t = self.phase as f32 * (1. / TURN);
        let t = t * t * (3. - 2. * t);
        let warp = self.pitch_drift + t * (self.next_drift - self.pitch_drift);
        let pressure = self.weight_drift + t * (self.next_weight - self.weight_drift);
        let position = self.phase.wrapping_add((TURN * warp) as i32 as u32);
        let core = (1. + pressure)
            * w.spectra
                .sample(table, position, (settings.opening + pressure).clamp(0., 1.));
        self.partial[0] += self.lift * (core - self.partial[0]);
        self.partial[1] += self.lift * (self.partial[0] - self.partial[1]);
        let body = self.partial[1];
        self.win[0] += self.height * (core - self.win[0]);
        self.win[1] += self.height * (self.win[0] - self.win[1]);
        let high = core - self.win[1];
        (self.win[1] + high * settings.edge + body * settings.body) * settings.pressure
    }
}

// A narrow cluster of reflections surrounds each harmonic. Rather than
// sampling sound at random, interpolate independent complex amplitudes.
// Bandwidth follows pitch, preserving the outline of a bowed chord.
#[derive(Clone, Copy, Default)]
struct Band {
    phase: u32,
    step: u32,
    size: f32,
    position: [f32; 4],
    slope: [f32; 4],
    remaining: u32,
    span: u32,
}
impl Band {
    fn retarget(&mut self, r: &mut Random) {
        self.remaining = (self.span as f32 * (0.74 + 0.53 * r.unit())) as u32;
        let rate = self.remaining as f32;
        let left = r.signed();
        let right = r.signed();
        let values = [
            left,
            right,
            0.47 * left + 0.8827 * r.signed(),
            0.47 * right + 0.8827 * r.signed(),
        ];
        for (i, x) in values.into_iter().enumerate() {
            self.slope[i] = (x - self.position[i]) / rate;
        }
    }
    fn new(hz: f32, number: usize, w: &Wave, soft: bool, r: &mut Random) -> Self {
        let h = (number + 1) as f32;
        let f = hz * h;
        let spread = if soft { 0.011 } else { 0.008 };
        let frequency = f * (1. + r.signed() * 0.003);
        let span = (w.rate / (0.93 + spread * f)) as u32;
        let freq = w.delta(frequency.min(0.40 * w.rate));
        let level = if f > 0.4 * w.rate {
            0.
        } else if soft {
            [1.01, 0.64, 0.42, 0.19, 0.13, 0.08, 0.06, 0.054][number]
        } else {
            [0.81, 0.69, 0.35, 0.29, 0.22, 0.18, 0.09, 0.073][number]
        };
        let size = level / (1. + (f / if soft { 1040. } else { 2100. }).powi(2));
        let phase = r.next();
        let mut band = Self {
            phase,
            step: freq,
            span: span.max(64),
            size,
            position: [0.; 4],
            slope: [0.; 4],
            remaining: 0,
        };
        band.retarget(r);
        for (v, inc) in band.position.iter_mut().zip(band.slope) {
            *v = inc * band.remaining as f32;
        }
        band.retarget(r);
        band
    }
    #[inline]
    fn sample(&mut self, w: &Wave, r: &mut Random, out: &mut Frame) {
        if self.remaining == 0 {
            self.retarget(r);
        }
        self.remaining -= 1;
        self.phase = self.phase.wrapping_add(self.step);
        let a = w.sin(self.phase) * self.size;
        let b = w.sin(self.phase.wrapping_add(0x40000000)) * self.size;
        for (x, delta) in self.position.iter_mut().zip(self.slope) {
            *x += delta;
        }
        out[0] += self.position[0] * a + self.position[1] * b;
        out[1] += self.position[2] * a + self.position[3] * b;
    }
}
#[derive(Default, Clone, Copy)]
struct Voice {
    damper: Damper,
    players: [Player; 4],
    bridge: crate::bridge::Bridge,
    velvet: Frame,
    presence: f32,
    string_tone: f32,
    opening: f32,
    move_in: f32,
    colour: [Band; 8],
    rng: Random,
    width: f32,
    table: usize,
    attack: f32,
    attack_mul: f32,
    level: f32,
    decay: f32,
    pressure: f32,
    speed: f32,
    pan: Frame,
    wait: u32,
    angle: u32,
    arc: u32,
    until: u32,
    motion: f32,
    slope: f32,
}
impl Voice {
    fn new(n: Note, w: &Wave, r: &mut Random, t: Touch) -> Self {
        let hz = n.hz(r);
        let hard = n.hardness(t);
        let slow = matches!(n.colour, Colour::Felt);
        let mut diffuse = Random::new(r.next());
        let mut pan = n.stereo();
        for p in &mut pan {
            *p /= n.gain;
        }
        Self {
            damper: Damper::for_note(&n, w.rate, 0.155 + 0.11 * t.sustain),
            players: std::array::from_fn(|i| Player::new(&n, hz, w, r, i)),
            table: Spectra::index(n.midi, n.colour),
            colour: std::array::from_fn(|i| Band::new(hz, i, w, slow, &mut diffuse)),
            velvet: [0.; 2],
            // Moving nearer the fingerboard softens the upper bridge
            // response. A quiet entrance takes longer to bloom.
            presence: pole(372. + 1850. * n.tone + 490. * hard, w.rate),
            string_tone: (0.95 - 1.43 * n.tone - 0.26 * t.metal).clamp(0., 0.81),
            opening: 1.,
            move_in: decay(0.052 + 0.13 * (1. - hard), w.rate),
            bridge: crate::bridge::Bridge::new(w.rate, slow, hz, &mut diffuse),
            rng: diffuse,
            width: if slow {
                0.41 + 0.14 * (1. - hard)
            } else {
                0.21 + 0.19 * (1. - hard)
            },
            attack: 1.,
            attack_mul: decay(n.rise * (1.22 - 0.50 * hard), w.rate),
            level: n.gain,
            decay: decay(n.fall * (0.78 + 0.48 * t.sustain), w.rate),
            pressure: (0.039 + 0.79 * hard + 0.13 * t.metal) * (if slow { 0.81 } else { 1. }),
            speed: 0.13 + 0.22 * hard,
            pan,
            wait: (n.delay * w.rate) as u32,
            angle: r.next(),
            arc: w.delta(0.071 + 0.088 * r.unit()).wrapping_mul(GROUP),
            until: 0,
            motion: 0.,
            slope: 0.,
        }
    }
    #[inline(always)]
    fn tick(&mut self, w: &Wave, bend: f32, level: f32, out: &mut Frame) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        if self.until == 0 {
            self.angle = self.angle.wrapping_add(self.arc);
            let target = w.sin(self.angle);
            self.slope = (target - self.motion) * STEP;
            let pressure = self.pressure + self.speed * (target + 0.48 * bend) - 0.14 * self.attack;
            for player in &mut self.players {
                player.update(w, bend, pressure);
            }
            self.until = GROUP;
        }
        self.until -= 1;
        self.motion += self.slope;
        let motion = self.motion;
        let [l, a, r, b] = self.players.each_mut().map(|p| p.step(w, self.table));
        let gain =
            self.level * (1. - self.attack) * level * self.damper.tick() * (1. + 0.21 * motion);
        let mut haze = [0.; 2];
        for band in &mut self.colour {
            band.sample(w, &mut self.rng, &mut haze);
        }
        let diffuse = self.width * (0.87 - 0.17 * motion) * (1. - 0.61 * self.attack);
        let direct = 1.02 - 0.78 * diffuse;
        let pulse = self
            .players
            .iter()
            .map(|player| player.release)
            .sum::<f32>();
        let body = self.bridge.step(pulse);
        let sound = [
            ((0.48 * l + 0.45 * a + 0.11 * r + 0.19 * b) * direct + diffuse * haze[0]) + body[0],
            ((0.48 * r + 0.45 * b + 0.11 * l + 0.19 * a) * direct + diffuse * haze[1]) + body[1],
        ];
        // Each attack first has a string component, followed by the
        // slower response of the player and body.
        let colour = self.string_tone + 0.18 * self.opening;
        for i in 0..2 {
            self.velvet[i] += self.presence * (sound[i] - self.velvet[i]);
            let signal = sound[i] + colour * (self.velvet[i] - sound[i]);
            out[i] += signal * gain * (1. - 0.33 * self.opening) * self.pan[i];
        }
        self.opening *= self.move_in;
        self.attack *= self.attack_mul;
        self.level *= self.decay;
    }
}
const VOICES: usize = 64;
pub struct Bank {
    voices: Box<[Voice]>,
    size: usize,
    random: [Random; PLAYERS],

    pub acoustic: Acoustic,
    pipes: [crate::pipe::Pipe; 6],
    pub touch: [Touch; PLAYERS],
}

impl Bank {
    pub fn new(seed: u32, w: &Wave) -> Self {
        Self::with_slots(seed, w, VOICES, 44)
    }
    pub fn small(seed: u32, w: &Wave) -> Self {
        Self::with_slots(seed, w, 7, 8)
    }
    fn with_slots(seed: u32, w: &Wave, bows: usize, plucked: usize) -> Self {
        Self {
            acoustic: Acoustic::new(w, seed, plucked),
            pipes: std::array::from_fn(|_| crate::pipe::Pipe::new(w.rate)),
            touch: [Touch::default(); PLAYERS],
            voices: vec![Voice::default(); bows].into_boxed_slice(),
            size: 0,
            random: std::array::from_fn(|i| {
                Random::new(seed ^ ((i + 1) as u32).wrapping_mul(0x9e3779b9))
            }),
        }
    }
    pub fn make_room(&mut self, onset: crate::release::Onset, rate: f32) -> u32 {
        let mut n = self.acoustic.make_room(onset, rate);
        for v in self.pipes.iter_mut().filter(|v| v.remaining > 0) {
            n += v.damper.yield_to(onset, rate)
        }
        n
    }
    pub fn play(&mut self, n: Note, w: &Wave, tone: crate::timbre::Colour) -> bool {
        let layer = n.colour.part() as usize;
        let touch = tone.touch(self.touch[layer]);
        let random = &mut self.random[layer];
        if matches!(n.colour, Colour::Pipe) {
            for p in self.pipes.iter_mut().filter(|p| p.remaining > 0) {
                p.damper.schedule(n.delay, 0.12, w.rate);
            }
            if let Some(p) = self.pipes.iter_mut().find(|p| p.remaining == 0) {
                p.excite(&n, w, touch, random);
                return true;
            }
            return false;
        }
        if !matches!(n.colour, Colour::Air | Colour::Felt) {
            return self.acoustic.play(&n, w, touch, random, tone);
        }
        if self.size == self.voices.len() {
            return false;
        }
        self.voices[self.size] = Voice::new(n, w, random, touch);
        self.size += 1;
        true
    }
    pub fn retain(&mut self, mask: u16, seconds: f32, w: &Wave) {
        let fade = decay(seconds, w.rate);
        for v in &mut self.voices[..self.size] {
            v.damper.retain(mask, fade);
        }
        for p in &mut self.pipes {
            p.damper.retain(mask, fade);
        }
        self.acoustic.retain(mask, fade);
    }
    pub fn prune(&mut self) {
        let mut k = 0;
        while k < self.size {
            if self.voices[k].level * self.voices[k].damper.gain < 0.000035 {
                self.size -= 1;
                self.voices[k] = self.voices[self.size];
            } else {
                k += 1;
            }
        }
    }
    #[inline]
    pub fn tick(&mut self, w: &Wave, bend: f32, level: f32, wind: f32) -> Tracks {
        let mut out = Tracks::default();
        for p in &mut self.pipes {
            if p.remaining > 0 {
                p.tick(w, wind, &mut out[Part::Wind as usize]);
            }
        }

        for v in &mut self.voices[..self.size] {
            v.tick(w, bend, level, &mut out[Part::Bow as usize]);
        }
        out
    }
}
