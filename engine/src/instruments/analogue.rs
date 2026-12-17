//! Held tones share a clock but have independent envelopes and pressure.
use super::{Change, Strike, Voicing};
use crate::{
    dsp::{Filter, saw},
    score::Mix,
    stage::{Part, Tracks},
    synth::{Frame, Random, Wave},
};
use std::f32::consts::PI;
const QUANTUM: u32 = 32;
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Ground,
    Cloud,
    Ribbon,
}

#[derive(Default, Copy, Clone)]
struct State {
    speed: f32,
    bright: f32,
    high_pass: f32,
    presence: f32,
    width: f32,
    gain: f32,
}
impl State {
    fn increments(self, to: Self) -> Self {
        let k = 1. / QUANTUM as f32;
        Self {
            speed: (to.speed - self.speed) * k,
            bright: (to.bright - self.bright) * k,
            high_pass: (to.high_pass - self.high_pass) * k,
            presence: (to.presence - self.presence) * k,
            width: (to.width - self.width) * k,
            gain: (to.gain - self.gain) * k,
        }
    }
    fn advance(&mut self, d: Self) {
        self.speed += d.speed;
        self.bright += d.bright;
        self.high_pass += d.high_pass;
        self.presence += d.presence;
        self.width += d.width;
        self.gain += d.gain;
    }
}
struct Voice {
    role: Role,
    tone: crate::timbre::Colour,
    phase: [f32; 3],
    tuning: [f32; 3],
    left: Filter,
    right: Filter,
    edge: [Filter; 2],
    sheen: [Filter; 2],
    formant: f32,
    colour: usize,
    current: State,
    delta: State,
    midi: i32,
    gate: f32,
    level: f32,
    pan: Frame,
    force: f32,
    pressure: f32,
    lift: f32,
    fall: f32,
    age: f32,
    drift: f32,
    bend: f32,
    pitch: f32,
    goal: f32,
    slide: f32,
    vibrato: f32,
    onset: f32,
    air_time: f32,
    focus: f32,
    span: f32,
}
impl Voice {
    fn new(role: Role, pan: f32, r: &mut Random) -> Self {
        let gap = match role {
            Role::Cloud => 0.0056,
            Role::Ribbon => 0.0029,
            Role::Ground => 0.00094,
        };
        Self {
            role,
            tone: Default::default(),
            phase: std::array::from_fn(|_| r.unit()),
            tuning: [
                1. - gap * (0.76 + r.unit() * 0.38),
                1. + gap * (0.72 + r.unit() * 0.54),
                1.0003,
            ],
            left: Filter::default(),
            right: Filter::default(),
            edge: [Filter::default(); 2],
            sheen: [Filter::default(); 2],
            formant: 0.,
            colour: 0,
            current: State::default(),
            delta: State::default(),
            midi: 0,
            gate: 0.,
            level: 0.,
            pan: [(1. - pan).sqrt(), (1. + pan).sqrt()],
            force: 0.,
            pressure: 0.,
            lift: 1.,
            fall: 1.,
            age: 0.,
            drift: r.unit() * 2. * PI,
            bend: 0.,
            pitch: 0.,
            goal: 0.,
            slide: 0.,
            focus: 0.,
            span: 0.,
            vibrato: 4.58 + 0.64 * r.unit(),
            onset: 1.,
            air_time: 0.,
        }
    }
    fn legato(&self, pitch: i32) -> bool {
        self.role == Role::Ribbon
            && self.level > 0.0038
            && (self.midi - pitch).abs() <= 3
            && self.gate > if pitch == self.midi { -0.18 } else { -0.095 }
    }
    fn note(&mut self, pitch: i32, gain: f32, duration: f32, force: f32, r: &mut Random) {
        let lead = self.role == Role::Ribbon;
        let hold = self.gate > 0.;
        let connected = self.legato(pitch);
        self.onset = if connected {
            0.21
        } else {
            (1.05 - 0.24 * duration).clamp(0.57, 1.)
        };
        if !connected {
            self.air_time = 0.;
        }
        let same = self.midi == pitch && hold && !lead;
        let bass = self.role == Role::Ground && self.level > 0.001;
        let interval = self.midi.abs_diff(pitch);
        self.midi = pitch;
        self.goal = 440. * 2f32.powf((pitch as f32 - 69.) / 12.);
        if !connected && !same && !bass {
            self.pitch = self.goal;
        }
        self.slide = if connected {
            if interval > 2 { 0.026 } else { 0.043 }
        } else if bass {
            0.026
        } else {
            0.005
        };
        if !same {
            self.age = 0.;
            self.bend = if lead && !connected {
                -0.008 - 0.009 * r.unit()
            } else {
                -0.002 * r.unit()
            };
        }
        let (open, close) = match self.role {
            Role::Ground => (0.89, 1.84),
            Role::Cloud => (1.63, 1.52),
            Role::Ribbon if connected => (0.034, 0.32),
            Role::Ribbon => (
                [0.087, 0.236, 0.147][self.colour]
                    * (1. - 0.31 * force)
                    * (0.71 + 0.27 * duration.min(1.4)),
                [0.40, 0.64, 0.51][self.colour] * (0.42 + 0.73 * duration).min(1.),
            ),
        };
        self.gate = duration;
        self.force = (force + 0.17 * self.tone.edge).clamp(0., 1.);
        self.lift = open * (0.71 + 0.56 * r.unit()) * (1. + 0.52 * self.tone.rise);
        self.fall = close * (0.77 + 0.35 * r.unit()) * (1. + 0.29 * self.tone.ring);
        self.pressure = gain;
        self.focus = duration * (0.18 + 0.54 * r.unit());
        self.span = if lead {
            0.052 + duration * 0.204
        } else {
            duration * (0.34 + 0.15 * r.unit())
        };
    }
    // Independent aftertouch: a rounded rise and release inside the
    // gate, with its own peak time for each finger of the chord.
    fn gesture(&self) -> f32 {
        let x = ((self.age - self.focus) / self.span.max(0.01)).clamp(-1., 1.);
        (1. - x * x).powi(2)
    }
    fn expression(&self) -> (f32, f32) {
        // A second touch on a held solo note relaxes between the two
        // pressure peaks. Its timing follows this note, not the global LFO.
        let mut push = self.gesture();
        let mut inflect = 0.;
        if self.role == Role::Ribbon {
            let sustain = ((self.span - 0.13) * 4.9).clamp(0., 1.);
            let center = if self.focus < 2.48 * self.span {
                self.focus + 1.82 * self.span
            } else {
                self.focus - 1.93 * self.span
            };
            let x = ((self.age - center) / (self.span * 0.76)).clamp(-1., 1.);
            let echo = sustain * (1. - x * x).powi(2);
            inflect = 0.0027 * push - 0.0022 * echo;
            push += 0.48 * echo;
        }
        (push, inflect)
    }
    fn update(&mut self, clock: f32, rate: f32, light: f32) {
        let sec = QUANTUM as f32 / rate;
        self.gate -= sec;
        self.age += sec;
        self.air_time = (self.air_time + sec).min(1.);
        let active = self.gate > 0.;
        let time = if active { self.lift } else { self.fall };
        self.level +=
            ((if active { self.pressure } else { 0. }) - self.level) * (sec / (time + sec));
        if !active && self.level < 1e-7 {
            self.level = 0.;
        }
        self.pitch += (self.goal - self.pitch) * (sec / (self.slide + sec));
        let phase = clock * 0.49 + self.drift;
        let breath = (phase * 0.51).sin();
        let swell = (0.48 + 0.32 * phase.sin() + 0.20 * (1.86 * phase).sin()).clamp(0., 1.);
        let (push, inflect) = self.expression();
        // The short pressure impulse and the late finger movement have
        // different spectra. There is no separate hiss or click layer.
        let impulse = if self.role == Role::Ribbon {
            self.onset * (-self.age * 9.3).exp()
        } else {
            0.
        };
        let (pressure, accent) = match self.role {
            Role::Ground => (
                0.67 * self.force + 0.22 * swell + 0.13 * push,
                0.83 + 0.29 * push,
            ),
            Role::Cloud => (
                0.36 * self.force + 0.24 * swell + 0.54 * push,
                0.81 + 0.57 * push,
            ),
            Role::Ribbon => (
                0.10 + 0.29 * self.force
                    + 0.12 * swell
                    + (0.75 * push + 0.34 * impulse) * self.force,
                0.55 + 0.53 * push + 0.24 * impulse,
            ),
        };
        let touch = (pressure + 0.36 * (light - 0.50) + 0.21 * self.tone.brightness).clamp(0., 1.);
        let (base, range, vib, depth) = match self.role {
            Role::Ground => (78., 620., 0.00037, 0.19),
            Role::Cloud => (316., [4240., 2820., 6550.][self.colour], 0.00167, 0.53),
            Role::Ribbon => match self.colour {
                0 => (847., 8920., 0.0062, 0.22),
                1 => (625., 4150., 0.0039, 0.34),
                _ => (790., 8400., 0.0062, 0.29),
            },
        };
        let vibrato = ((self.air_time - 0.13) * 1.94).clamp(0., 1.)
            * (self.vibrato * 2. * PI * clock + 0.43 * breath + 0.31 * (clock * 3.1).sin()).sin()
            * vib
            * (1. + 0.41 * self.tone.point);
        let bend = self.bend * (-self.age.max(0.) * 12.).exp();
        let pitch = self.pitch * (1. + 0.0016 * breath + vibrato + bend + inflect);
        let air = -1350. * self.tone.point
            + if self.role == Role::Ribbon {
                7530.
            } else {
                5600.
            };
        self.formant = (PI * ((air + 2450. * swell + 1720. * push) / rate).min(0.32)).tan();
        let aim = State {
            speed: pitch / rate,
            bright: (PI * ((base + 0.82 * pitch + range * touch * touch) / rate).min(0.32)).tan(),
            high_pass: PI * (pitch * (2.46 + 0.83 * touch) + 1050. + 640. * push) / rate,
            presence: (0.14 + 0.99 * touch + 0.32 * impulse).min(1.18),
            width: 0.39
                + 0.18 * (phase * 0.88).sin()
                + 0.09 * breath
                + 0.071 * push
                + 0.07 * self.tone.point,
            gain: self.level * accent * (1. - depth + depth * 1.51 * swell),
        };
        self.delta = self.current.increments(aim);
    }
    #[inline]
    fn sample(&mut self) -> Frame {
        self.current.advance(self.delta);
        let control = self.current;
        if control.gain < 1e-9 || control.speed <= 0. {
            return [0.; 2];
        }
        let mut z = [0.; 3];
        for (i, (p, tune)) in self.phase.iter_mut().zip(self.tuning).enumerate() {
            let inc = control.speed * tune;
            *p += inc;
            if *p >= 1. {
                *p -= 1.;
            }
            z[i] = saw(*p, inc);
        }
        let triangle = 1. - 4. * (self.phase[2] - 0.5).abs();
        let shifted = self.phase[2] + control.width;
        let reed = saw(
            if shifted > 1. { shifted - 1. } else { shifted },
            control.speed,
        ) - z[2];
        let (x, y, damping, drive) = match self.role {
            Role::Ground => {
                let p = self.phase[2] - 0.5;
                let core = 16. * p * (p.abs() - 0.5);
                let floor = core * (0.83 - 0.13 * self.tone.brightness)
                    + (0.14 + 0.12 * self.tone.edge) * reed
                    - (0.33 + 0.15 * self.tone.brightness) * z[2];
                (floor - 0.12 * z[0], floor - 0.12 * z[1], 1.24, 1.28)
            }
            Role::Cloud => {
                // Shape an octave from the same oscillator, behind its fundamental.
                let octave = 1. - 4. * ((2. * self.phase[2]).fract() - 0.5).abs();
                let upper = (self.phase[2] * 2.).fract();
                let air = saw(upper, 2. * control.speed);
                let bed = [0.24, 0.29, 0.14][self.colour] * triangle
                    + 0.067 * reed
                    + 0.18 * octave
                    + (0.10 + 0.20 * control.presence) * air;
                let bow = [0.42, 0.28, 0.67][self.colour] * (1. + 0.28 * self.tone.brightness);
                let bed = bed + self.tone.point * (0.16 * reed - 0.18 * octave);
                (
                    bed + bow * z[0] + 0.09 * z[1],
                    bed + bow * z[1] + 0.09 * z[0],
                    1.13,
                    1.13,
                )
            }
            Role::Ribbon => {
                let p = self.phase[2] - 0.5;
                let body = 16. * p * (p.abs() - 0.5);
                let twin = 0.58 * reed - 0.66 * z[2];
                let arc = |phase: f32| {
                    let d = phase - 0.5;
                    16. * d * (d.abs() - 0.5)
                };
                let octave = arc((2. * self.phase[2]).fract());
                let primary = match self.colour {
                    0 => {
                        1.11 * body + 0.084 * triangle - 0.11 * z[2]
                            + (0.13 + 0.068 * control.presence) * octave
                    }
                    1 => 0.71 * body + 0.18 * triangle + octave * (0.09 + 0.13 * control.presence),
                    _ => 0.65 * body + 0.115 * triangle + 0.35 * (z[2] - reed * 0.32),
                };
                // One pressure curve, several physical excitations. The
                // shared pitch stays on axis while the secondary rank drifts.
                use crate::oscillator::{Model, exciter};
                let p = self.phase[2];
                let q = self.phase[0];
                let index = (0.22 + 0.42 * control.presence + 0.27 * self.tone.edge).clamp(0., 1.);
                let primary = match self.tone.family {
                    1 => {
                        0.34 * primary + 1.23 * exciter(Model::Wire, p, q, (2. * p).fract(), index)
                    }
                    2 => {
                        0.20 * primary + 1.42 * exciter(Model::Rotor, p, q, (3. * q).fract(), index)
                    }
                    3 => {
                        0.29 * primary
                            + 1.61
                                * exciter(Model::Reed, p, (2. * q).fract(), (3. * p).fract(), index)
                    }
                    4 => 0.64 * primary + 0.28 * arc(self.phase[0]) + 0.25 * triangle - 0.15 * z[1],
                    5 => 0.42 * primary + 0.50 * body + 0.17 * twin - 0.27 * octave,
                    6 => {
                        0.58 * primary + 0.35 * body + 0.25 * arc((3. * p).fract()) + 0.19 * octave
                    }
                    _ => primary,
                };
                // Round instruments get their upper edge from the
                // articulated exciter. A brass high-pass would mask them.
                let grit = match self.tone.family {
                    1 => 0.12,
                    2 => 0.46,
                    3 => 0.16,
                    4 => 0.72,
                    5 => 0.33,
                    _ => 1.,
                };
                let mut color = [0.; 2];
                // Independent high-pass resonance moves across the upper
                // harmonics. Keep the core out of this path, so closing
                // the filters changes the vowel without losing the pitch.
                for i in 0..2 {
                    let edge = twin * [0.65, 0.42, 0.85][self.colour] - z[i] * 0.62;
                    let (lo, band) = self.edge[i].split(edge, control.high_pass, 0.86);
                    let high = edge - lo - 0.86 * band;
                    let body = match self.colour {
                        0 => primary - 0.078 * z[i],
                        1 => {
                            primary
                                + 0.38 * arc(self.phase[i])
                                + 0.11 * arc((self.phase[i] * 3.).fract())
                        }
                        _ => primary + 0.40 * z[i] + 0.12 * arc((self.phase[1 - i] * 2.).fract()),
                    };
                    color[i] = primary
                        + (body - primary) * grit
                        + grit
                            * (high + 0.24 * band)
                            * [0.54, 0.18, 0.32][self.colour]
                            * control.presence;
                }
                (color[0], color[1], [0.79, 1.31, 0.98][self.colour], 0.95)
            }
        };
        let mut l = self.left.low(x * drive, control.bright, damping);
        let mut r = self.right.low(y * drive, control.bright * 0.984, damping);
        // A broad pressure-driven upper band. The excitation is the same
        // pair of band-limited oscillators as the body of the note, so the
        // shimmer vanishes with the keys and cannot leave a noise floor.
        if self.role != Role::Ground {
            let width = if self.role == Role::Ribbon {
                0.61
            } else {
                0.74
            };
            let lift = if self.role == Role::Ribbon {
                let edge = match self.tone.family {
                    1 | 3 => 0.13,
                    2 | 5 => 0.45,
                    4 => 0.71,
                    _ => 1.,
                };
                edge * [0.81, 0.20, 0.63][self.colour] * control.presence.powi(2)
            } else {
                [0.55, 0.22, 0.45][self.colour] * control.presence
            };
            let air = |band: &mut Filter, edge: f32| band.split(edge, self.formant, width).1;
            l += lift * air(&mut self.sheen[0], z[0] - 0.37 * z[2]);
            r += lift * air(&mut self.sheen[1], z[1] - 0.37 * z[2]);
        }
        let soft = |x: f32| control.gain * x / (1. + 0.69 * x * x).sqrt();
        [soft(l) * self.pan[0], soft(r) * self.pan[1]]
    }
}
pub(super) struct Analogue {
    random: Random,
    soloist: Random,
    // Staggering one arrival must not swap another finger's pressure.
    cloud: [Random; 3],
    colour: usize,
    bass: Voice,
    chord_bank: [[Voice; 3]; 2],
    bank: usize,
    lead: [Voice; 3],
    solo: usize,
    pending: Option<(u32, Strike, crate::timbre::Voice)>,
    clock: f64,
    steps: u32,
}
impl Analogue {
    pub fn new(seed: u32) -> Self {
        let mut r = Random::new(seed ^ 0xadac8025);
        Self {
            bass: Voice::new(Role::Ground, 0., &mut r),
            chord_bank: std::array::from_fn(|_| {
                std::array::from_fn(|i| Voice::new(Role::Cloud, [-0.55, 0.18, 0.52][i], &mut r))
            }),
            lead: std::array::from_fn(|i| {
                Voice::new(Role::Ribbon, [-0.082, -0.068, -0.055][i], &mut r)
            }),
            solo: 0,
            pending: None,
            colour: 0,
            clock: 0.,
            steps: 0,
            random: r,
            soloist: Random::new(seed ^ 0x0dfa78c1),
            cloud: [0x621cf14b, 0x5210ac85, 0x1760000a].map(|s| Random::new(seed ^ s)),
            bank: 1,
        }
    }
    // Before the next downbeat, let two upper voices adopt the chord
    // already in the room. They use bank 1 and yield to bank 0. No new
    // low note and no keyboard stab are added over a departing beat.
    pub fn bridge(&mut self, notes: [i32; 3], weight: f32) -> [i32; 2] {
        let mut played = [0; 2];
        for (slot, (index, level)) in played.iter_mut().zip([(0, 0.021), (2, 0.016)]) {
            *slot = notes[index];
            let v = &mut self.chord_bank[self.bank][index];
            v.note(notes[index], level * weight, 8.0, 0.34, &mut self.random);
            v.lift = 0.77;
            v.fall = 0.71;
        }
        played
    }
    pub fn release(&mut self) {
        self.pending = None;
        for v in self
            .chord_bank
            .iter_mut()
            .flatten()
            .chain(&mut self.lead)
            .chain([&mut self.bass])
        {
            v.gate = 0.;
            v.fall = v.fall.min(0.74);
        }
    }
    pub fn harmony(&mut self, notes: Voicing, cast: crate::timbre::Cast) {
        if notes.starts_chord() {
            self.bank ^= 1;
            self.colour = notes.colour;
            for (i, v) in self.chord_bank[1 - self.bank].iter_mut().enumerate() {
                if let Change::Hold { lane, from } = notes.change
                    && lane == i
                    && v.midi == from
                {
                    // Release is scheduled musically, including during tempo changes.
                    v.gate = v.gate.max(3.2);
                    continue;
                }
                if notes.chord.contains(v.midi) {
                    v.gate = v.gate.min(0.73);
                } else {
                    v.gate = v.gate.min(0.);
                    v.fall = v.fall.min(0.58);
                }
            }
            // Carry the oscillator, filters and envelope to the new
            // finger. Avoid a second onset, even when the chord inverts.
            let (first, second) = self.chord_bank.split_at_mut(1);
            let (live, old) = if self.bank == 0 {
                (&mut first[0], &mut second[0])
            } else {
                (&mut second[0], &mut first[0])
            };
            for (i, previous) in notes.ties.iter().copied().enumerate() {
                if previous == 0 {
                    continue;
                }
                let key = &mut live[i];
                std::mem::swap(key, &mut old[usize::from(previous - 1)]);
                debug_assert_eq!(key.midi, notes.upper[i].pitch);
                key.gate = notes.upper[i].seconds;
                key.pressure = notes.upper[i].level;
                key.force = notes.upper[i].velocity;
                key.lift = 0.46;
                key.bend = 0.;
            }
            let low = notes.bass;
            self.bass.tone = cast.voice(4).physical();
            self.bass.note(
                low.pitch,
                low.level,
                low.seconds,
                low.velocity,
                &mut self.random,
            );
        } else if let Change::Resolve(lane) = notes.change {
            let old = &mut self.chord_bank[1 - self.bank][lane];
            old.gate = 0.;
            old.fall = 0.29;
        }
        for (i, (key, n)) in self.chord_bank[self.bank]
            .iter_mut()
            .zip(notes.upper)
            .enumerate()
        {
            if !notes.attacks(i) {
                continue;
            }
            key.tone = cast.voice(7).physical();
            key.note(n.pitch, n.level, n.seconds, n.velocity, &mut self.cloud[i]);
            if notes.starts_chord() {
                key.lift *= notes.bloom[i];
            } else {
                key.lift = 0.34;
            }
            key.colour = notes.colour;
        }
    }
    pub fn prepare(&mut self, n: Strike, delay: f32, rate: f32, tone: crate::timbre::Voice) {
        debug_assert!(self.pending.is_none() && delay < 0.1);
        self.pending = Some(((rate * delay).round() as u32, n, tone));
    }
    fn ribbon(&mut self, n: Strike, tone: crate::timbre::Voice) {
        let pitch = n.pitch;
        let last = &mut self.lead[self.solo];
        // A leap is re-attacked while the previous note rings out at
        // its own pitch. Only a close, connected step can slide.
        if !last.legato(pitch) {
            last.gate = 0.;
            last.fall = if pitch == last.midi {
                0.052
            } else {
                [0.18, 0.31, 0.21][self.colour]
            };
            self.solo = (self.solo + 1) % self.lead.len();
        }
        self.lead[self.solo].tone = tone.physical();
        self.lead[self.solo].colour = self.colour;
        self.lead[self.solo].note(pitch, n.level, n.seconds, n.velocity, &mut self.soloist);
    }
    #[inline]
    pub fn play(&mut self, w: &Wave, m: Mix, gains: [f32; 3], parts: &mut Tracks) {
        if let Some((frames, key, voice)) = &mut self.pending {
            if *frames == 0 {
                let (key, voice) = (*key, *voice);
                self.pending = None;
                self.ribbon(key, voice);
            } else {
                *frames -= 1;
            }
        }
        if self.steps == 0 {
            let time = self.clock as f32;
            self.clock += QUANTUM as f64 / w.rate as f64;
            self.steps = QUANTUM;
            for v in self.chord_bank.iter_mut().flatten() {
                v.update(time, w.rate, m.light);
            }
            self.bass.update(time, w.rate, m.light);
            for v in &mut self.lead {
                v.update(time, w.rate, m.light);
            }
        }
        self.steps -= 1;
        let amount = m.neon.sqrt() * (0.86 + 0.32 * m.energy);
        let deep = self.bass.sample();
        let [a, b, c] = self.lead.each_mut().map(Voice::sample);
        let mut wide = [0.; 2];
        for v in self.chord_bank.iter_mut().flatten() {
            let x = v.sample();
            wide[0] += x[0];
            wide[1] += x[1];
        }
        for j in 0..2 {
            parts[Part::Bass as usize][j] += amount * gains[0] * 1.35 * deep[j];
            parts[Part::Bow as usize][j] += amount * gains[1] * 1.28 * wide[j];
            parts[Part::Keys as usize][j] += amount * gains[2] * 1.56 * (a[j] + b[j] + c[j]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile() -> Mix {
        Mix {
            neon: 1.,
            bpm: 50.,
            light: 0.58,
            energy: 0.37,
            ..Default::default()
        }
    }
    #[test]
    fn independent_pressure_moves_the_spectrum_while_one_chord_holds() {
        let mut music = Analogue::new(782357);
        let mut score = crate::neon::Neon::new(782357, 38);
        music.harmony(
            score.step(0, 38, profile()).harmony.unwrap(),
            Default::default(),
        );
        let chord = &mut music.chord_bank[0];
        let mut peaks = [0.; 3];
        for (idx, v) in chord.iter_mut().enumerate() {
            let width = v.span;
            let top = v.focus;
            let sample = |v: &mut Voice, at: f32| {
                v.age = at;
                v.current = State::default();
                v.update(0., 48000., 0.58);
                v.delta.bright * QUANTUM as f32 * 48000. / PI
            };
            let before = sample(v, top - width);
            let at = sample(v, top);
            let after = sample(v, top + width);
            assert!(at > before + 500. && at > after + 500.);
            peaks[idx] = top;
        }
        peaks.sort_by(f32::total_cmp);
        assert!(peaks[2] - peaks[0] > 0.6);
    }

    #[test]
    fn ribbon_breathes_twice_in_a_sustained_note_without_a_second_attack() {
        let mut rand = Random::new(1784);
        for length in [0.2, 3.2] {
            let mut v = Voice::new(Role::Ribbon, 0., &mut rand);
            v.note(65, 0.014, length, 0.7, &mut rand);
            let mut peaks = Vec::new();
            let (mut a, mut b) = (0., 0.);
            for i in 0..=1000 {
                v.age = length * i as f32 / 1000.;
                let (pressure, pitch_change) = v.expression();
                assert!((0.0..=1.01).contains(&pressure) && pitch_change.abs() < 0.003);
                if a < b && b >= pressure && b > 0.2 {
                    peaks.push(b);
                }
                (a, b) = (b, pressure);
            }
            peaks.sort_by(f32::total_cmp);
            assert_eq!(peaks.len(), if length < 1. { 1 } else { 2 });
            assert!(*peaks.last().unwrap() > 0.99);
            if length > 1. {
                assert!((peaks[0] - 0.48).abs() < 0.01);
            }
            assert_eq!(v.gate, length);
        }
    }

    #[test]
    fn wide_interval_attacks_at_target_while_small_steps_can_slide() {
        let mut rand = Random::new(77);
        let mut v = Voice::new(Role::Ribbon, 0., &mut rand);
        v.note(60, 0.014, 3., 0.7, &mut rand);
        v.level = 0.013;
        v.note(62, 0.014, 3., 0.8, &mut rand);
        assert!(v.pitch < v.goal);
        v.note(72, 0.014, 3., 0.8, &mut rand);
        assert_eq!(v.pitch, v.goal);
        assert!(v.bend.abs() < 0.018);
    }
}

#[cfg(test)]
mod continuity {
    use super::*;
    use crate::instruments::{Change, Voicing};
    #[test]
    fn a_common_note_changes_finger_without_a_second_attack() {
        let mut x = Analogue::new(192);
        let chord = crate::harmony::Chord::new(36, 5, true);
        let first = Voicing {
            change: Change::Chord,
            ties: [0; 3],
            chord,
            bass: Strike::held(33, 0.023, 4., 0.3),
            upper: [52, 57, 64].map(|p| Strike::held(p, 0.012, 5., 0.6)),
            bloom: [1.; 3],
            colour: 0,
        };
        x.harmony(first, Default::default());
        let at = x.bank;
        let v = &mut x.chord_bank[at][1];
        v.phase = [0.183, 0.275, 0.513];
        v.age = 2.47;
        v.level = 0.009;
        v.gate = -0.05;
        let second = Voicing {
            change: Change::Chord,
            ties: [2, 0, 0],
            upper: [57, 60, 67].map(|p| Strike::held(p, 0.023, 4., 0.3)),
            ..first
        };
        x.harmony(second, Default::default());
        let v = &x.chord_bank[x.bank][0];
        assert_eq!((v.midi, v.level, v.age, v.gate), (57, 0.009, 2.47, 4.));
        assert_eq!(v.phase, [0.183, 0.275, 0.513]);
        assert!(
            !x.chord_bank[at]
                .iter()
                .any(|n| n.midi == 57 && n.level > 0.)
        );
    }
}
