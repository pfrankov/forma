//! Conditional synthesis from a compact model of instrument response.
//! Given a key and a touch, predict six coefficients for the evolution
//! of each partial. The generated partials have no recorded phase or PCM.
use super::{Contact, Mode, Touch};
use crate::synth::{Colour, Damper, Frame, Note, Random, Wave, decay};
use std::f32::consts::TAU;
mod curves;

const PARTIALS: usize = 28;
const FEATURES: usize = 6;
const POINTS: usize = 14;
const TIMES: [f32; POINTS] = [
    0.005, 0.013, 0.026, 0.045, 0.078, 0.13, 0.21, 0.325, 0.50, 0.77, 1.14, 1.69, 2.48, 3.60,
];

type Coefficients = [[i8; FEATURES]; PARTIALS];
struct Map {
    low: f32,
    spacing: f32,
    count: usize,
    scale: f32,
    spread: f32,
    time: [[f32; POINTS]; FEATURES],
    field: &'static [Coefficients],
    variation: [Coefficients; 4],
}

impl Map {
    // A continuous regression over pitch and velocity. Four independent
    // coordinates vary the mode balance *jointly*, preserving co-movement.
    fn estimate(
        &self,
        pitch: f32,
        pressure: f32,
        r: &mut Random,
        output: &mut [[f32; POINTS]; PARTIALS],
    ) {
        let x = ((pitch - self.low) / self.spacing).clamp(0., (self.count - 1) as f32);
        let a = (x as usize).min(self.count - 2);
        let u = x - a as f32;
        let weights = [
            (1. - u) * (1. - pressure),
            u * (1. - pressure),
            (1. - u) * pressure,
            u * pressure,
        ]
        .map(|k| k * self.scale);
        let idx = [a, a + 1, a + self.count, a + 1 + self.count];
        let nuance = [0.; 4].map(|_: f32| (r.signed() + r.signed()) * self.spread * 0.61);
        for (h, env) in output.iter_mut().enumerate() {
            env.fill(0.);
            for k in 0..FEATURES {
                let mut coefficient = 0.;
                for j in 0..4 {
                    coefficient += weights[j] * self.field[idx[j]][h][k] as f32
                        + nuance[j] * self.variation[j][h][k] as f32;
                }
                for (value, loading) in env.iter_mut().zip(self.time[k]) {
                    *value += coefficient * loading;
                }
            }
            for y in env {
                *y = y.max(0.).powi(2);
            }
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Partial {
    resonator: Mode,
    level: f32,
    slope: f32,
    spread: f32,
}
#[derive(Default)]
pub(super) struct Resonance {
    pub(super) damper: Damper,
    pub(super) midi: i32,
    pub(super) lane: usize,
    pub(super) channel: usize,
    pub(super) active: bool,
    wait: u32,
    nodes: [[f32; POINTS]; PARTIALS],
    timing: [u32; POINTS],
    elapsed: u32,
    remaining: u32,
    next: usize,
    count: usize,
    partials: [Partial; PARTIALS],
    unisons: [Mode; 6],
    pickup: f32,
    pan: Frame,
    exit: u32,
    edge: f32,
    relax: f32,
    last: f32,
    touch: Contact,
    gate: u32,
    release: f32,
    shift: f32,
    settle: f32,
    guide: super::guide::Guide,
    coupling: f32,
    bridge: Mode,
    feed: f32,
}
impl Resonance {
    pub fn new(rate: f32) -> Self {
        Self {
            guide: super::guide::Guide::new(rate),
            ..Self::default()
        }
    }
    pub(super) fn lift(&mut self, delay: f32, fade: f32, rate: f32) -> u32 {
        // The key can already be in its ordinary release. Leave its
        // envelope alone until the next finger actually approaches.
        let onset = crate::release::Onset::note(self.midi, delay - self.wait as f32 / rate);
        self.gate = self.gate.min(self.elapsed + onset.after(rate));
        self.damper.schedule(onset.delay, fade, rate)
    }
    pub(super) fn excite(
        &mut self,
        n: &Note,
        w: &Wave,
        t: Touch,
        r: &mut Random,
        pluck: Option<super::hand::Pluck>,
        tone: crate::timbre::Colour,
    ) {
        self.lane = pluck.map_or(0, |p| p.lane);
        let piano = matches!(n.colour, Colour::Piano | Colour::Grand);
        let grand = matches!(n.colour, Colour::Grand);
        let (channel, fit, stiffness) = match n.colour {
            Colour::String => (0, &curves::NYLON, 0.47),
            Colour::Harp => (1, &curves::HARP, 0.69),
            Colour::Grand => (2, &curves::GRAND, 0.91),
            Colour::Piano => (2, &curves::UPRIGHT, 0.68),
            _ => unreachable!(),
        };
        self.channel = channel;
        let hard =
            (n.hardness(t) * 0.89 + 0.43 * n.velocity - 0.18 + 0.052 * r.signed()).clamp(0., 1.);
        let pitch = n.midi as f32;
        let hz = n.hz(r);
        let stiff = if piano {
            (0.00038 + 0.000021 * (pitch - 60.)).clamp(0.00006, 0.00086)
        } else {
            (0.000063 + 0.000004 * (pitch - 60.)).max(0.000013)
        };
        let stiff = stiff * (0.68 + 0.57 * t.metal + 0.12 * r.unit());
        fit.estimate(pitch + 0.27 * r.signed(), hard, r, &mut self.nodes);
        self.damper = Damper::new(n.midi);
        self.midi = n.midi;
        self.wait = (n.delay * w.rate) as u32;
        let mut energy = [0.; POINTS];
        let mut count = 0;
        let felt = ((n.rise - 0.08) * 2.5).clamp(0., 1.);
        // Reduce the midrange peak only beyond full felt contact in both
        // the written gesture and the actual attack. A slower instrument
        // alone must not darken the next phrase.
        let projection = if grand {
            let full = 0.48 * tone.rise_scale().max(1.);
            0.54 - 0.48 * ((n.rise - full) * 4.).clamp(0., 1.)
        } else {
            0.54
        };
        let place = match n.colour {
            Colour::Grand => 0.117 + 0.011 * r.signed(),
            Colour::Piano => 0.126 + 0.019 * r.signed(),
            Colour::String => pluck.unwrap().point,
            Colour::Harp => 0.24 + 0.13 * r.unit(),
            _ => unreachable!(),
        };
        // The same string length and contact position apply to its
        // spectral envelope, dispersive string and soundboard response.
        let reach = if piano { 0.34 } else { 0.63 };
        // A stopped bridge-side pluck and a bright fingernail over the
        // sound hole previously converged on almost the same spot.
        let place = match (pluck, tone.family) {
            (Some(_), 2) => 0.048 + 0.23 * place + 0.034 * tone.point,
            (Some(_), 6) => 0.215 + 0.59 * place + 0.063 * tone.point,
            _ => place * (1. + reach * tone.point),
        }
        .clamp(0.048, 0.48);
        let stiff = stiff * (1.0 + 0.30 * tone.brightness);
        // A bridge senses the slope at the end of the displaced string.
        // Complement the learned body response with a velocity-dependent
        // force term. This is especially important near soundboard nodes.
        self.coupling = if let Some(p) = pluck {
            0.45 + 0.17 * hard + 0.14 * p.edge
        } else if matches!(n.colour, Colour::Harp) {
            0.46
        } else {
            0.
        };
        let bright_harp = matches!(n.colour, Colour::Harp) && matches!(tone.family, 4 | 6);
        let board = pluck.map(|p| p.radiation(n.midi, tone.ring));
        if self.coupling > 0. {
            self.guide
                .excite(w, hz, place, hard, t.sustain, pluck.is_none());
            if bright_harp {
                self.guide.damp(hz, 0.52);
            } else if let Some((main, _)) = board {
                self.guide.damp(hz, main * 1.31);
            }
        }
        self.coupling *= match tone.family {
            1 => 0.56,
            2 if pluck.is_some() => 0.54,
            2 => 1.36,
            3 => 0.74,
            4 => 1.13,
            5 => 0.46,
            6 => 1.48,
            _ => 1.,
        };
        // The measured treble already contains the hammer attack. A
        // second, full-strength impulse can drown the fundamental in
        // its own octave. Scale only the extra excitation. Recover the
        // written rise so a fast action alone cannot change a slow key.
        let transfer = if piano {
            let quick = ((0.24 - n.rise / tone.rise_scale()) / 0.15).clamp(0., 1.);
            let high = ((pitch - 57.) / 13.).clamp(0., 1.);
            let bright = (0.74 + 0.95 * tone.brightness + 0.34 * tone.edge).clamp(0., 1.);
            1. - quick * bright * (0.28 + 0.72 * high) * (0.97 - 0.23 * hard)
        } else {
            1.
        };
        let primary = self.nodes[0];
        let drive = match n.colour {
            Colour::String => 0.24 + 0.36 * hard,
            Colour::Grand => 0.31 + 0.46 * hard,
            Colour::Piano => 0.35 + 0.40 * hard,
            Colour::Harp => 0.83 + 0.51 * hard,
            _ => unreachable!(),
        };
        let width_hz = if piano {
            1210. + 1930. * hard
        } else {
            1450. + 2260. * hard
        };
        let string_tone = pluck.map_or(1., |x| {
            if x.open {
                1.14
            } else {
                0.94 + 0.027 * x.lane as f32
            }
        });
        let scale = (std::f32::consts::PI * place).sin();
        let width = if piano { 0.31 } else { 0.18 };
        // Compute both slopes at the envelope knots, never per sample.
        let radiation = if let Some((main, reserve)) = board {
            TIMES.map(|t| {
                let age = (t - 0.016).max(0.) / main;
                (1. - reserve) * (-age).exp() + reserve * (-0.23 * age).exp()
            })
        } else {
            [1.; POINTS]
        };

        let split = if grand {
            0.00083 + 0.0011 * r.unit()
        } else if piano {
            0.00131 + 0.0014 * r.unit()
        } else {
            0.0019 + 0.0016 * r.unit()
        };
        let split = split * (1. + 0.34 * tone.ring);
        for (i, (partial, env)) in self.partials.iter_mut().zip(&mut self.nodes).enumerate() {
            let h = (i + 1) as f32;
            let f = hz * h * ((1. + stiff * h * h) / (1. + stiff)).sqrt();
            if f > w.rate * 0.41 || f > 9170. {
                break;
            }
            let pickup = if piano {
                1.
            } else {
                string_tone * (0.56 + 0.62 * (h * place * std::f32::consts::PI).sin().abs())
            };
            let tilt = if i == 0 {
                1.
            } else {
                (0.82 + 0.39 * t.metal + 0.13 * r.signed()) * pickup
            };
            let tilt = if piano {
                let lid = if grand { 2580. } else { 1870. };
                // On the very soft night pedals let the board project
                // the middle modes. No extra hammer click, no boost at
                // the bell-like top of the register.

                let centre = (if grand { 1240. } else { 834. }) * (1. + 0.30 * tone.point);
                let board = if i == 0 {
                    0.
                } else {
                    projection * felt / (1. + ((f - centre) / 485.).powi(2))
                };
                tilt * (1. + board) / (1. + (f / (lid * (0.75 + 0.49 * hard))).powi(4)).sqrt()
            } else if pluck.is_some() && i > 0 && i < 4 {
                (0.91 + 0.13 * hard) * tilt
            } else {
                tilt
            };
            let position = (std::f32::consts::PI * h * place).sin().abs() / scale;
            let force = drive * position
                / h.powf(if piano { 1.77 } else { 1.49 })
                / (1. + (f / width_hz).powi(4)).sqrt();
            // Moving the hammer changes which partials are excited. Keep
            // the first harmonic as an anchor, then normalise per knot.
            let tilt = if i == 0 {
                tilt
            } else {
                let node = (std::f32::consts::PI * h * place).sin().abs();
                let geometry = if piano { 0.50 } else { 0.33 };
                tilt * (1. + geometry * (node - 0.58))
                    * (1. + 0.35 * tone.brightness * (h - 1.).min(4.) / 4.)
            };
            // A pick close to the bridge, a felt stop and a freely
            // vibrating string do not simply differ by a static low-pass.
            // Families move energy between modes and damp them separately.
            let even = i % 2 == 1;
            let colour = match tone.family {
                1 => {
                    if i > 2 {
                        0.21
                    } else if i > 0 {
                        0.64
                    } else {
                        1.
                    }
                }
                2 => {
                    if i == 0 {
                        0.72
                    } else if i < 5 {
                        1.76
                    } else {
                        1.31
                    }
                }
                3 => {
                    if even {
                        0.17
                    } else if i == 0 {
                        1.
                    } else {
                        2.0
                    }
                }
                4 => {
                    if i == 1 || i == 3 {
                        1.88
                    } else {
                        0.91
                    }
                }
                5 => {
                    if i == 1 {
                        1.59
                    } else if i >= 3 {
                        0.28
                    } else {
                        0.95
                    }
                }
                6 => {
                    if i == 0 {
                        0.79
                    } else if even {
                        1.80
                    } else {
                        1.51
                    }
                }
                _ => 1.,
            };
            // A nylon string loses its point of contact quickly. Do not
            // turn a body node into a permanent notch in every partial.
            let colour = if piano {
                // All hammers strike near the end of a string. Even a
                // very soft key must retain its octave and its twelfth.
                1. + 0.35 * (colour - 1.)
            } else if pluck.is_some() && i > 0 {
                match (tone.family, i) {
                    (1, 1..=4) => 0.93,
                    (1, _) => 0.56,
                    (3, 1) => 0.83,
                    (3, _) if even => 0.42,
                    // At centre contact the odd modes carry the note.
                    // Ease their emphasis as the speaking length shrinks.
                    (3, _) => {
                        let high = ((pitch - 65.) / 10.).clamp(0., 1.);
                        1.12 - 0.68 * high
                    }
                    (2 | 6, _) => colour * 0.80,
                    _ => colour,
                }
            } else {
                colour
            };
            // The higher modes of a short, fretted string die away
            // while its two transverse components still carry the note.
            let fret_loss = pluck.map_or(0., |hand| {
                let stopped = if hand.open { 0.5 } else { 1. };
                stopped * (f / 1720.).powi(2)
            });
            let damping = match tone.family {
                1 => 1.80,
                2 if pluck.is_some() => 5.7,
                2 => 1.04,
                3 => 0.32,
                4 => 0.18,
                5 => 2.74,
                6 => 0.57,
                _ => 0.,
            };
            // The initial compression of the felt excites a wider
            // spectrum than the string can sustain. The two components
            // share the same strike position and inharmonic partials.
            let strike = if piano {
                (0.48 + 0.45 * hard) * position
                    / h
                    / (1. + (f / (2700. + 2980. * hard)).powi(4)).sqrt()
            } else {
                0.
            };
            let mut peak = 0_f32;
            for (j, v) in env.iter_mut().enumerate() {
                if i != 0 {
                    let a = if piano {
                        let age = TIMES[j] * (h - 1.);
                        let attack = strike * (1. - 0.58 * felt) / (1. + 12. * age);
                        let ring = force / (1. + 1.83 * age);
                        *v /= 1. + 0.55 * age;
                        transfer * (attack * primary[3] + ring * primary[j])
                    } else {
                        let tau = 1. / (1. + TIMES[j] * 0.27 * h);
                        let earlier = primary[j.saturating_sub(1)] * (1. - tau);
                        force * tau * (earlier + primary[j] * tau)
                    };
                    *v = (*v * *v + a * a).sqrt();
                }
                *v *= radiation[j] * tilt * colour
                    / (1. + fret_loss * (0.062 + 1.45 * TIMES[j]))
                    / (1. + damping * TIMES[j] * (h - 1.) * 0.46);
                // Leave the finger contact intact. The bright harp voices
                // then shed energy quickly, with a longer tail near the root.
                if bright_harp {
                    let age = (TIMES[j] - 0.026).max(0.);
                    let reserve = 0.51 / (1. + 0.55 * i as f32);
                    let rate = (3.7 + 2.7 * i as f32) * (1.13 - 0.51 * hard);
                    *v *= reserve + (1. - reserve) * (-age * rate).exp();
                }
                energy[j] += *v * *v;
                peak = peak.max(*v);
            }
            if peak > 0.0028 || i < 6 {
                count = i + 1;
            }
            let phase = (2.1 * f * 0.00351).sin() + TAU * 0.41 * r.signed();
            let (s, c) = phase.sin_cos();
            let mut oscillator = Mode::new(f, 100., c, w.rate);
            oscillator.y = s;
            *partial = Partial {
                resonator: oscillator,
                spread: width * r.signed(),
                ..Default::default()
            };
            if i < 6 {
                let drift = if i % 2 == 0 {
                    1. + split
                } else {
                    1. - split * 0.79
                };
                self.unisons[i] = Mode::new(f * drift, 1.14 + 0.65 * r.unit(), c, w.rate);
                self.unisons[i].y = s;
            }
        }
        self.count = count;
        self.pan = n.stereo();
        let scale = (0.64 + 0.33 * hard) / energy.into_iter().fold(0., f32::max).sqrt().max(0.25);
        for p in &mut self.pan {
            *p *= scale;
        }
        self.pickup = if grand {
            0.29
        } else if piano {
            0.36
        } else {
            0.21
        };
        let time =
            (n.fall / stiffness).powf(0.71) * (0.65 + 0.78 * t.sustain) * (0.92 + 0.18 * r.unit());
        let time = time
            * pluck.map_or(1., |x| x.length)
            * match tone.family {
                1 => 1.27,
                2 if pluck.is_some() => 0.70,
                2 => 0.88,
                3 => 1.19,
                4 => 1.23,
                5 => 0.71,
                _ => 1.,
            };
        let time = if piano {
            // Holding the key delays the damper, without stretching the
            // hammer transient across the full written duration.
            time.sqrt() * (1. - 0.008 * (pitch - 60.)).clamp(0.71, 1.19)
        } else if pluck.is_some() {
            time.sqrt()
        } else {
            time
        };
        let at = if piano {
            0.74 + 0.21 * (1. - hard) + 0.40 * felt
        } else {
            (1.12 - 0.32 * hard + 2.40 * n.rise).clamp(0.65, 1.57)
        };
        self.timing =
            TIMES.map(|x| (w.rate * (x.min(0.075) * at + (x - 0.075).max(0.) * time)) as u32);
        self.exit = (w.rate * (0.32 + 0.63 * time)) as u32;
        self.next = 0;
        self.elapsed = 0;
        self.remaining = 0;
        self.active = true;
        self.edge = w.rate / (TAU * hz)
            * if piano {
                0.025 + 0.074 * hard
            } else {
                0.097 + 0.18 * hard
            };
        self.relax = decay(0.018 + 0.014 * hard, w.rate);
        self.last = 0.;
        self.bridge = Mode::new(hz * (1. + 0.0015 * r.signed()), n.fall * 0.71, 0., w.rate);
        self.feed = if piano { 1.39 / (w.rate * n.fall) } else { 0. };
        let natural = (n.fall
            * pluck.map_or(1., |x| x.length)
            * w.rate
            * (1.19 + 0.67 * t.sustain)
            * (0.89 + 0.22 * r.unit())) as u32;
        // The score moves the damper. The decay and spectrum of the
        // vibrating string stay independent of the moment of release.
        self.gate = n
            .gate
            .map_or(natural, |g| (w.rate * g.seconds).round() as u32);
        self.release = decay(
            if piano {
                0.066 + 0.089 * t.sustain
            } else {
                0.077 + 0.092 * t.sustain
            },
            w.rate,
        );
        self.touch.play(n, w, t, r, true);
        self.shift = TAU * hz / w.rate
            * if piano {
                0.0011 + 0.0011 * hard
            } else {
                0.0028 + 0.0069 * hard
            };
        self.settle = decay(
            if piano {
                0.048
            } else {
                0.028 + 0.076 * r.unit()
            },
            w.rate,
        );
    }
    fn advance(&mut self) {
        if self.next > POINTS {
            self.active = false;
            return;
        }
        self.remaining = if self.next == POINTS {
            self.exit
        } else {
            self.timing[self.next].saturating_sub(self.elapsed).max(1)
        };
        let step = 1. / self.remaining as f32;
        for (p, env) in self.partials[..self.count].iter_mut().zip(&self.nodes) {
            let target = if self.next == POINTS {
                0.
            } else {
                env[self.next]
            };
            p.slope = (target - p.level) * step;
        }
        self.next += 1;
    }
    #[inline]
    pub(super) fn tick(&mut self, bridge: f32, out: &mut Frame) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        if self.remaining == 0 {
            self.advance();
            if !self.active {
                return;
            }
        }
        let mut a = 0.;
        let mut b = 0.;
        if self.elapsed >= self.gate {
            self.damper.retain(0, self.release);
            if self.touch.count != 0 && !self.damper.done() {
                let mut impact = [0.; 2];
                self.touch.tick(&mut impact);
                for (v, x) in out.iter_mut().zip(impact) {
                    *v += self.damper.level() * x;
                }
            }
        }
        if self.shift > 1e-8 {
            let mut delta = self.shift;
            for partial in &mut self.partials[..self.count] {
                let m = &mut partial.resonator;
                m.x -= delta * m.y;
                m.y += delta * m.x;
                delta += self.shift;
            }
            self.shift *= self.settle;
        }
        for partial in &mut self.partials[..self.count] {
            partial.level += partial.slope;
            let v = partial.resonator.step(0.) * partial.level;
            a += v;
            b += v * partial.spread;
        }
        for (i, (m, p)) in self.unisons.iter_mut().zip(&self.partials).enumerate() {
            let x = m.step(0.) * p.level * self.pickup;
            a += x;
            b += if i % 2 == 0 { 0.71 * x } else { -0.68 * x };
        }
        if self.coupling > 0. {
            // The polarised bridge force moves the body along with the
            // measured string modes. No independent sample or second pitch.
            let force = self.guide.sample();
            a = a * (1. - 0.31 * self.coupling) + force * self.coupling;
            b += 0.13 * self.coupling * force;
        }
        let bite = (a - self.last) * self.edge;
        self.edge *= self.relax;
        self.last = a;
        let amp = self.damper.tick();
        if self.channel == 2 {
            let ring = self.bridge.step(bridge * self.feed);
            out[0] += ring * amp * self.pan[0] * 2.7;
            out[1] += ring * amp * self.pan[1] * 3.8;
        }
        out[0] += (a + b + bite) * amp * self.pan[0];
        out[1] += (a - b + bite) * amp * self.pan[1];
        self.remaining -= 1;
        self.elapsed += 1;
        if self.damper.done() {
            self.active = false;
        }
    }
}

// Calibrate the steady and forceful bow spectra separately. The notes
// themselves are continuously re-articulated in synth::Player.
pub(crate) fn bow_curve(viola: bool, pitch: i32, opening: f32, stroke: usize) -> [f32; PARTIALS] {
    let model = if viola {
        &curves::VIOLA
    } else {
        &curves::CELLO
    };
    let mut r = Random::new(0x4a3941 ^ pitch as u32);
    let mut env = [[0.; POINTS]; PARTIALS];
    model.estimate(pitch as f32, opening, &mut r, &mut env);
    env.map(|a| match stroke {
        0 => 0.12 * a[3] + 0.21 * a[4] + 0.29 * a[5] + 0.38 * a[6],
        1 => 0.15 * a[6] + 0.31 * a[7] + 0.26 * a[8] + 0.28 * a[9],
        _ => 0.19 * a[9] + 0.26 * a[10] + 0.31 * a[11] + 0.24 * a[12],
    })
}

// Use the first body bloom as a second pickup, sharing the same modes.
pub(super) fn pizzicato(pitch: i32, force: f32, random: &mut Random) -> [f32; PARTIALS] {
    let mut response = [[0.; POINTS]; PARTIALS];
    curves::PLUCKBASS.estimate(pitch as f32, force, random, &mut response);
    response.map(|a| 0.24 * a[3] + 0.49 * a[4] + 0.27 * a[5])
}

#[test]
fn a_released_string_keeps_its_envelope_until_the_finger_approaches() {
    let rate = 48000.;
    let mut x = Resonance::new(rate);
    x.damper = Damper::new(67);
    let mut y = x.damper;
    let natural = decay(0.16, rate);
    x.damper.retain(0, natural);
    y.retain(0, natural);
    let delay = 0.036;
    assert_eq!(x.lift(delay, 0.026, rate), 1);
    assert_eq!(x.lift(delay, 0.048, rate), 0);
    let due = crate::release::Onset::note(67, delay).after(rate);
    for _ in 0..due {
        assert_eq!(x.damper.tick(), y.tick());
    }
    assert!(x.damper.tick() < y.tick());
}

#[test]
fn a_slow_grand_does_not_soften_later_keys_like_the_opening_touch() {
    let w = Wave::new(48000.);
    let tone = crate::timbre::Colour {
        family: 6,
        rise: 0.33,
        ..Default::default()
    };
    let octave = |rise| {
        let n = Note {
            gate: None,
            midi: 67,
            velocity: 0.34,
            colour: Colour::Grand,
            gain: 0.011,
            pan: 0.,
            rise,
            fall: 3.8,
            tone: 0.32,
            delay: 0.,
        };
        let mut v = Resonance::new(w.rate);
        v.excite(&n, &w, Touch::default(), &mut Random::new(321), None, tone);
        v.nodes[1][2] / v.nodes[0][2]
    };
    // Both ordinary touches already use the whole felt surface.
    let usual = octave(0.488);
    assert_eq!(usual, octave(0.50));
    assert!(octave(0.814) < usual);
}

#[test]
fn hammer_octave_survives_centre_contact_and_the_upper_modes_settle_first() {
    let w = Wave::new(48000.);
    let mut v = Resonance::new(w.rate);
    for (colour, midi, family) in [(Colour::Piano, 58, 3), (Colour::Grand, 67, 1)] {
        let n = Note {
            gate: None,
            midi,
            velocity: 0.36,
            colour,
            gain: 0.01,
            pan: 0.,
            rise: 0.46,
            fall: 3.8,
            tone: 0.32,
            delay: 0.,
        };
        let tone = crate::timbre::Colour {
            family,
            ..Default::default()
        };
        v.excite(
            &n,
            &w,
            Touch::default(),
            &mut Random::new(782357),
            None,
            tone,
        );
        let balance = |i: usize| {
            let body = v.nodes[0][i].powi(2) + v.nodes[1][i].powi(2);
            let upper: f32 = v.nodes[2..v.count].iter().map(|a| a[i].powi(2)).sum();
            upper / body
        };
        assert!(v.nodes[1][3] > 0.19 * v.nodes[0][3]);
        assert!(balance(2) > 2. * balance(9));
        assert!(v.timing[2] < 1680);
    }
}
