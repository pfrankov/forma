//! Live Pulse exciters. They share the sample voices' gates, filter and
//! saturation, but have no tape length or sample transposition ceiling.
use crate::{acoustic::Mode, dsp::saw, synth::decay};
mod course;
pub use course::Contact;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Model {
    #[default]
    Recording,
    // One wide pulse and a slightly beating second rank.
    Ensemble,
    // Narrow pulse with a closing duty cycle and an octave.
    Resonant,
    // Triangle-like sub with a short square-wave attack.
    Sub,
    // Hollow octave bass, detuned above a single steady fundamental.
    Square,
    Reed,
    Rotor,
    Wire,
    // Narrow pair of free reeds with a decaying second harmonic.
    Pair,
    Pluck,
    Purl,
    Swell,
    Horn,
    // The three contacts share the same dispersive string model.
    Bridge,
    Unison,
    Plectrum,
    // Pitch falls into the resonant skin; the upper modes die first.
    Membrane,
    Fingerboard,
    // A soft thumb on a stopped string and its two short body modes.
    Stopped,
    Cavity,
}
#[derive(Clone, Copy, Default)]
pub struct Oscillator {
    model: Model,
    modes: [Mode; course::MODES],
    phase: [f32; 3],
    step: [f32; 3],
    edge: f32,
    relax: f32,
    bend: f32,
    settle: f32,
}
fn circle(phase: f32) -> f32 {
    if phase >= 1. { phase - 1. } else { phase }
}
fn pulse(p: f32, step: f32, width: f32) -> f32 {
    // Remove the DC offset even while the duty cycle moves.
    saw(p, step) - saw(circle(p + width), step) + 2. * width - 1.
}
// Smooth periodic approximation, with continuous slope at phase wrap.
pub(super) fn curve(x: f32) -> f32 {
    let p = (x - x.floor()) - 0.5;
    let y = 16. * p * (p.abs() - 0.5);
    y * (0.775 + 0.225 * y.abs())
}

/// Independent carriers share the played pitch, never an unrelated chord.
/// e controls the *index* of the attack. Volume follows the real gate.
pub(super) fn exciter(family: Model, p: f32, q: f32, r: f32, e: f32) -> f32 {
    match family {
        Model::Reed => {
            let mouth = curve(p) + 0.38 * curve(r) + 0.11 * e * curve(q);
            let pressure = mouth * (1.13 + 0.73 * e);
            0.55 * pressure / (1. + pressure * pressure).sqrt() + 0.067 * curve(q)
        }
        Model::Rotor => {
            let edge = curve(2. * p) * (0.035 + 0.137 * e);
            let tine = curve(r) * (0.012 + 0.078 * e * e);
            0.365 * curve(p + edge) + 0.142 * curve(q + tine) + 0.046 * curve(2. * p)
        }
        Model::Wire => {
            let pair = curve(p) + 0.61 * curve(q);
            let contact = curve(r) * (0.11 + 0.16 * e) + 0.11 * e * curve(3. * p);
            0.315 * pair + contact + 0.068 * e * e * curve(4. * q)
        }
        _ => unreachable!(),
    }
}
impl Oscillator {
    pub fn new(
        model: Model,
        ratio: f32,
        rate: f32,
        pan: f32,
        glide: f32,
        contact: Contact,
    ) -> Self {
        let hz = 440. * ratio;
        if matches!(model, Model::Bridge | Model::Plectrum | Model::Fingerboard) {
            return Self {
                model,
                modes: contact.strike(model, hz, rate, pan),
                ..Self::default()
            };
        }
        let d = hz / rate;
        let right = pan >= 0.;
        let (interval, tail) = match model {
            Model::Pluck => ([1., if right { 1.0028 } else { 0.9972 }, 3.002], 0.058),
            Model::Purl => ([1., if right { 1.0014 } else { 0.9986 }, 2.001], 0.088),
            Model::Unison => (
                [
                    1.,
                    if right { 1.0063 } else { 0.9937 },
                    (4.9 + 0.39 * pan) / hz,
                ],
                0.32,
            ),
            Model::Swell | Model::Horn => (
                [
                    1.,
                    if right { 1.0031 } else { 0.9969 },
                    (4.55 + 0.39 * pan) / hz,
                ],
                0.24,
            ),
            Model::Reed => ([1., 2.001, 3.001], 0.132),
            Model::Rotor => ([1., if right { 1.0017 } else { 0.9983 }, 3.004], 0.091),
            Model::Wire => ([1., if right { 1.003 } else { 0.997 }, 2.0009], 0.266),
            Model::Ensemble => ([1., if right { 1.0058 } else { 0.9946 }, 2.002], 0.47),
            Model::Resonant => ([1., 2.0008, 0.5], 0.094),
            Model::Membrane => ([1., 1.594, 2.138], 0.022),
            Model::Stopped => ([1., 1.998, 3.004], 0.117),
            Model::Cavity => ([2.002, 4.024, 5.015], 0.053),
            Model::Sub => ([1., 2.0007, 3.], 0.046),
            Model::Square => ([1., 2.004, 1.996], 0.136),
            Model::Pair => ([1., if right { 1.0022 } else { 0.9978 }, 2.001], 0.185),
            Model::Recording | Model::Bridge | Model::Plectrum | Model::Fingerboard => {
                unreachable!()
            }
        };
        let spread = match (model, right) {
            (Model::Pluck | Model::Purl | Model::Swell | Model::Horn, true) => 0.21,
            (Model::Pluck | Model::Purl | Model::Swell | Model::Horn, false) => 0.32,
            (Model::Unison, true) => 0.18,
            (Model::Unison, false) => 0.42,
            (Model::Pair, true) => 0.20,
            (Model::Pair, false) => 0.30,
            (_, true) => 0.31,
            (_, false) => 0.79,
        };
        Self {
            model,
            modes: Default::default(),
            bend: if glide == 0. {
                0.
            } else {
                2f32.powf(glide / 12.) - 1.
            },
            settle: if glide == 0. {
                0.
            } else if model == Model::Membrane {
                decay(0.0048, rate)
            } else if matches!(model, Model::Cavity | Model::Stopped) {
                decay(0.047, rate)
            } else {
                decay(0.014 + 0.0014 * glide.abs(), rate)
            },
            phase: match model {
                Model::Membrane => [0., 0.15, 0.41],
                Model::Stopped => [0.03, 0.43, 0.17],
                Model::Cavity => [0.41, 0.18 + 0.17 * pan, 0.26],
                _ => [0.25, spread, 0.53],
            },
            step: interval.map(|f| f * d),
            edge: 1.,
            relax: decay(tail, rate),
        }
    }
    /// Move the partials, but not the envelope, to the contact point
    /// of the string recording they reinforce.
    pub fn align(&mut self, frames: f32) {
        for (phase, step) in self.phase.iter_mut().zip(self.step) {
            *phase = (*phase + frames * step).fract();
        }
    }

    #[inline(always)]
    pub fn tick(&mut self) -> f32 {
        if matches!(
            self.model,
            Model::Bridge | Model::Plectrum | Model::Fingerboard
        ) {
            return self.modes.iter_mut().map(|v| v.step(0.)).sum();
        }
        let [p, q, r] = self.phase;
        let [a, b, c] = if self.model == Model::Membrane {
            // Two time constants for one skin. Contact, shell tension
            // and the eventual pitch all share the same phase integral.
            let slide = 1. + self.bend + 2.68 * self.edge;
            self.bend *= self.settle;
            self.step.map(|step| step * slide)
        } else if self.bend.abs() > 1e-5 {
            let slide = 1. + self.bend;
            self.bend *= self.settle;
            self.step.map(|s| s * slide)
        } else {
            self.step
        };
        let vibrato = if matches!(self.model, Model::Swell | Model::Horn | Model::Unison) {
            let onset = 1. - self.edge;
            0.0044 * onset * onset * curve(r)
        } else {
            0.
        };
        self.phase = [
            circle(p + a * (1. + vibrato)),
            circle(q + b * (1. + vibrato)),
            circle(r + c),
        ];
        let env = self.edge;
        self.edge *= self.relax;
        match self.model {
            Model::Reed | Model::Rotor | Model::Wire => exciter(self.model, p, q, r, env),
            Model::Pluck | Model::Purl => {
                let soft = self.model == Model::Purl;
                let v = p + env
                    * if soft {
                        0.046 * curve(r)
                    } else {
                        0.015 * curve(q)
                    };
                let main = 0.55 * curve(v) + 0.16 * curve(q);
                let edge = if soft { 0.18 } else { 0.27 };
                let ring = edge * (0.52 + 0.82 * env) * curve(3. * v) + 0.091 * env * curve(5. * v);
                let body = if soft {
                    0.084 * curve(r)
                } else {
                    0.025 * curve(2. * q)
                };
                // The edge of the pick bends the string briefly. High
                // partials from the two sides of that same displacement
                // recede sooner than the rounded body.
                let tip = pulse(v - v.floor(), a, 0.33 + 0.14 * env);
                let contact = env * (0.17 * tip - 0.105 * saw(q, b) + 0.079 * curve(4. * q));
                main + ring + body + contact
            }
            Model::Unison => {
                // The wide reed moves from a closed vowel to an open
                // one without changing pitch or retriggering the note.
                let wave = curve(r);
                let width = 0.24 + 0.17 * env + 0.043 * wave;
                let pair = -0.36 * saw(p, a) - 0.31 * saw(q, b);
                let mouth = -0.18 * pulse(p, a, width) - 0.14 * pulse(q, b, 0.49 - width * 0.6);
                let throat = 0.089 * curve(3. * p) + 0.071 * curve(2. * q);
                pair + mouth + (1. - env * 0.62) * throat + 0.096 * curve(p)
            }
            Model::Swell | Model::Horn => {
                // A reed's pressure controls both its asymmetric transfer
                // and the overtone balance as the breath opens.
                let pressure = 1. - env;
                let lip = curve(p) + 0.37 * curve(q);
                let sat = lip / (1. + (0.53 + 0.47 * pressure) * lip * lip).sqrt();
                let brass = if self.model == Model::Horn {
                    0.97
                } else {
                    0.76
                };
                let reed = curve(2. * p) * (0.12 + 0.17 * pressure)
                    + 0.117 * curve(3. * q)
                    + 0.072 * pressure * curve(4. * p);
                let ranks = -0.27 * saw(p, a) - 0.15 * saw(q, b);
                0.39 * sat + brass * (1.25 * ranks + reed) + 0.024 * env * curve(5. * p)
            }
            Model::Pair => {
                // Both ranks reinforce the struck fundamental. The ramp's
                // first partial has the opposite polarity to curve().
                // Start close together, then drift apart as the key rings.
                let body = 0.20 * curve(p) + 0.099 * curve(q);
                let ranks = 0.35 * saw(p, a) + 0.22 * saw(q, b);
                let touch = pulse(r, c, 0.26 + 0.21 * env);
                body - (0.61 + 0.28 * env) * ranks + (0.038 + 0.064 * env) * touch
            }
            Model::Ensemble => {
                0.45 * saw(p, a) + 0.43 * saw(q, b) + 0.13 * pulse(r, c, 0.29 + 0.13 * env)
            }
            Model::Resonant => {
                0.38 * saw(p, a)
                    + 0.39 * pulse(p, a, 0.23 + 0.37 * env)
                    + 0.18 * env * saw(q, b)
                    + 0.18 * saw(r, c)
            }
            Model::Membrane => {
                let body = 0.85 * curve(p);
                let contact = env * env * (0.128 * curve(q) + 0.075 * curve(r));
                body + contact + 0.060 * env * curve(2. * p)
            }
            Model::Stopped => {
                let tip = curve(q) * (0.081 + 0.099 * env) + curve(r) * 0.054 * env;
                0.74 * curve(p + 0.028 * curve(r) * env) + tip
            }
            Model::Cavity => {
                let mouth = curve(p + 0.047 * env * curve(r));
                let palm = -0.26 * env * saw(q, b) + 0.31 * curve(q);
                0.46 * mouth + palm + (0.053 + 0.17 * env) * curve(r) + 0.09 * env * curve(3. * p)
            }
            Model::Sub => {
                let t = 1. - 4. * (p - 0.5).abs();
                // Let the second and third partials sustain the perceived
                // pitch as the finger attack decays. Use the same phases.
                let body = 1. - 4. * (q - 0.5).abs();
                let edge = 1. - 4. * (r - 0.5).abs();
                0.58 * t * (1.28 - 0.28 * t * t)
                    + (1. - 0.56 * env) * (0.177 * body + 0.109 * edge)
                    + env * (0.13 * pulse(q, b, 0.49) + 0.05 * saw(r, c))
            }
            Model::Square => {
                let core = 1. - 4. * (p - 0.5).abs();
                let width = 0.39 + 0.085 * env;
                0.34 * core
                    + 0.24 * pulse(p, a, width)
                    + (0.06 + 0.085 * env) * (saw(q, b) + 0.77 * saw(r, c))
            }
            Model::Recording | Model::Bridge | Model::Plectrum | Model::Fingerboard => {
                unreachable!()
            }
        }
    }
}
