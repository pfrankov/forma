//! Bass pickup and sounding body. Each partial has its own loading,
//! stiffness and damping. One hand stops the previous note at the instant
//! the next one is played. The same string can swell into a long pedal.
use super::{Mode, Touch, resonance};
use crate::synth::{Damper, Frame, Note, Random, Wave, decay};
use std::f32::consts::PI;

const HARMONICS: usize = 32;

// Broad pickup responses at three registers. The strongest overtone
// moves from the second to the third, then back as the string shortens.
// A continuous field over pitch, with no note events, PCM or phase data.
const LOW: [f32; HARMONICS] = [
    1.17, 1.36, 0.48, 0.19, 0.32, 0.48, 0.28, 0.12, 0.13, 0.12, 0.1, 0.041, 0.089, 0.034, 0.026,
    0.019, 0.053, 0.037, 0.039, 0.032, 0.009, 0.014, 0.016, 0.01, 0.009, 0.013, 0.016, 0.013,
    0.009, 0.008, 0.009, 0.006,
];
const MIDDLE: [f32; HARMONICS] = [
    1.24, 0.83, 1.32, 0.22, 0.202, 0.316, 0.245, 0.18, 0.071, 0.151, 0.085, 0.073, 0.098, 0.06,
    0.087, 0.096, 0.087, 0.08, 0.056, 0.033, 0.024, 0.019, 0.018, 0.015, 0.019, 0.014, 0.012,
    0.009, 0.012, 0.018, 0.014, 0.011,
];
const HIGH: [f32; HARMONICS] = [
    1.21, 1.19, 0.82, 0.312, 0.11, 0.143, 0.27, 0.26, 0.25, 0.103, 0.058, 0.071, 0.132, 0.089,
    0.055, 0.016, 0.023, 0.021, 0.017, 0.038, 0.022, 0.016, 0.014, 0.008, 0.012, 0.009, 0.012,
    0.008, 0.008, 0.01, 0.009, 0.011,
];

#[derive(Default)]
struct StringVoice {
    modes: [Mode; HARMONICS],
    image: [f32; HARMONICS],
    count: usize,
    delay: u32,
    gate: u32,
    live: bool,
    damp: Damper,
    release: f32,
    onset: f32,
    rise: f32,
    pan: Frame,
    shift: f32,
    pair: [Mode; 4],
    sustain: bool,
    drive: [f32; 18],
    pressure: Mode,
    refresh: u8,
    settle: f32,
}
impl StringVoice {
    fn excite(&mut self, n: &Note, w: &Wave, t: Touch, r: &mut Random, finger: f32) {
        let hz = n.hz(r);
        let pedal = n.rise > 0.1;
        let hard = (0.6 * n.hardness(t) + 0.4 * n.velocity + finger * 0.032).clamp(0., 1.);
        let bright = (0.49 * t.metal + 0.51 * hard).clamp(0., 1.);
        let position = 0.226 + finger * 0.021 + 0.043 * r.signed() - 0.061 * hard;
        let weight = 0.47 + 0.26 * hard + 0.24 * t.metal;
        let bridge = resonance::pizzicato(n.midi, hard, r);
        let (a, b, amount) = if hz < 76. {
            (&LOW, &MIDDLE, ((hz - 54.) / 22.).max(0.))
        } else {
            (&MIDDLE, &HIGH, ((hz - 76.) / 24.).min(1.))
        };
        let stiffness = 0.000013 + 0.000012 * t.metal;
        let mut energy = 0.;
        let open = 0.68 + 0.73 * t.sustain;
        let point = 0.076 + 0.005 * r.signed();
        let softness = if pedal { 0.43 + 0.37 * bright } else { 1. };
        self.sustain = pedal;
        self.count = if pedal { 14 } else { HARMONICS };
        for i in 0..self.count {
            let h = (i + 1) as f32;
            let f = hz * h * ((1. + stiffness * h * h) / (1. + stiffness)).sqrt();
            if f > w.rate * 0.41 {
                self.count = i;
                break;
            }
            let target = a[i] + (b[i] - a[i]) * amount;
            let motion = (PI * position * h).sin();
            let pickup = (PI * point * h).sin();
            let drive = if i == 0 {
                1.
            } else if i < 3 {
                (0.84 + 0.31 * bright) * (0.85 + 0.21 * motion.abs())
            } else {
                (0.74 + 0.47 * motion.abs()) * (0.62 + 0.56 * pickup.abs()) * (0.34 + 1.34 * bright)
            };
            let electric = target * drive;
            let wood = bridge.get(i).copied().unwrap_or(0.);
            let amp = if i == 0 {
                1.16 + 0.15 * wood
            } else {
                (weight * electric + (1. - weight) * wood) * softness
            };
            let slope = if i > 2 {
                0.23 + 0.053 * h + 0.00119 * f
            } else {
                0.67 + 0.073 * h
            };
            let life = if pedal {
                f32::INFINITY
            } else {
                open * (0.98 + 0.08 * r.unit()) / slope
            };
            let phase = if motion * pickup < 0. { PI } else { 0. };
            let (s, c) = (phase + 0.11 * h + 0.22 * r.signed()).sin_cos();
            self.modes[i] = Mode::new(f, life, c * amp, w.rate);
            self.modes[i].y = s * amp;
            if pedal && i < 4 {
                // Two orthogonal motions of a sustained string share
                // the attack but exchange energy slowly across the note.
                let split = [1.0019, 0.9987, 1.0015, 0.9983][i];
                let strength = [0.097, 0.32, 0.26, 0.15][i];
                self.pair[i] = Mode::new(f * split, life * 0.83, strength * amp * c, w.rate);
                self.pair[i].y = strength * amp * s;
            }
            self.image[i] = if f < 105. {
                0.
            } else {
                // The two pickups see different sections of the moving
                // string. Centre the floor and vary upper modes in pairs.
                let polarity = if i % 2 == 0 { 1. } else { -1. };
                let velocity = r.signed();
                if pedal {
                    (0.09 + 0.06 * bright) * velocity
                } else {
                    polarity * (0.214 + 0.048 * velocity + 0.041 * bright)
                }
            };
            energy += amp * amp;
        }
        if pedal {
            for (level, mode) in self
                .drive
                .iter_mut()
                .zip(self.modes[..14].iter().chain(&self.pair))
            {
                *level = mode.x * mode.x + mode.y * mode.y;
            }
            self.pressure = Mode::new(0.047 + 0.067 * r.unit(), f32::INFINITY, 1., w.rate);
        }
        self.pan = n
            .stereo()
            .map(|v| v * (0.86 + 0.24 * hard) / energy.sqrt().max(0.2));
        self.onset = 1.;
        self.rise = decay(
            if pedal {
                n.rise * (1.29 - 0.64 * hard)
            } else {
                0.0009 + 0.0037 * (1. - hard) + n.rise * 0.05
            },
            w.rate,
        );
        self.shift = if pedal {
            0.
        } else {
            2. * PI * hz / w.rate * (0.001 + 0.0062 * hard)
        };
        self.settle = decay(0.027 + 0.011 * r.unit(), w.rate);
        self.delay = (n.delay * w.rate) as u32;
        self.gate = if let Some(g) = n.gate {
            (g.seconds * w.rate).round() as u32
        } else if pedal {
            u32::MAX
        } else {
            (n.fall * w.rate * (0.78 + 0.36 * t.sustain)) as u32
        };
        self.release = decay(
            if pedal {
                n.fall * (0.74 + 0.51 * t.sustain)
            } else {
                0.009 + 0.018 * t.sustain
            },
            w.rate,
        );
        self.damp = Damper::new(n.midi);
        self.live = true;
    }
    #[inline]
    fn step(&mut self, out: &mut Frame) {
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        if self.gate == 0 {
            self.damp.retain(0, self.release)
        } else if self.sustain && self.gate == u32::MAX {
            // Replace only rounding losses of the undamped rotations.
            // Neither the phase nor the excitation is restarted.
            self.refresh = self.refresh.wrapping_add(1);
            if self.refresh == 0 {
                for (m, level) in self.modes[..14]
                    .iter_mut()
                    .chain(&mut self.pair)
                    .chain([&mut self.pressure])
                    .zip(self.drive.into_iter().chain([1.]))
                {
                    let scale = (level / (m.x * m.x + m.y * m.y).max(1.0e-19)).sqrt();
                    m.x *= scale;
                    m.y *= scale;
                }
            }
        } else {
            self.gate -= 1;
        }
        let mut mid = 0.;
        let mut side = 0.;
        let mut bend = 0.;
        for i in 0..self.count {
            bend += self.shift;
            let m = &mut self.modes[i];
            m.x -= bend * m.y;
            m.y += bend * m.x;
            let sample = m.step(0.);
            mid += sample;
            side += sample * self.image[i];
        }
        if self.sustain {
            for (i, voice) in self.pair.iter_mut().enumerate() {
                let sample = voice.step(0.);
                mid += sample;
                if i > 0 {
                    side += [0., 0.61, -0.48, 0.78][i] * sample;
                }
            }
        }
        self.shift *= self.settle;
        let pressure = if self.sustain {
            1. + 0.27 * self.pressure.step(0.)
        } else {
            1.
        };
        let level = (1. - self.onset) * self.damp.tick() * pressure;
        self.onset *= self.rise;
        out[0] += (mid + side) * self.pan[0] * level;
        out[1] += (mid - side) * self.pan[1] * level;
        self.live = !self.damp.done();
    }
}

#[derive(Default)]
pub(super) struct Bass {
    strings: [StringVoice; 4],
    alternate: bool,
}
impl Bass {
    pub fn play(&mut self, n: &Note, w: &Wave, t: Touch, r: &mut Random) -> bool {
        let pedal = n.rise > 0.1;
        let wait = (w.rate * n.delay) as u32;
        for voice in &mut self.strings {
            if voice.live {
                voice.gate = voice.gate.min(wait.saturating_sub(voice.delay));
                voice.release = voice
                    .release
                    .min(decay(if pedal { 0.35 * n.rise } else { 0.0091 }, w.rate));
            }
        }
        self.alternate = !self.alternate;
        if let Some(voice) = self.strings.iter_mut().find(|x| !x.live) {
            voice.excite(n, w, t, r, if self.alternate { 1. } else { -1. });
            return true;
        }
        false
    }
    pub fn retain(&mut self, mask: u16, fade: f32) {
        for voice in &mut self.strings {
            voice.damp.retain(mask, fade);
        }
    }
    #[inline]
    pub fn tick(&mut self) -> Frame {
        let mut out = [0.; 2];
        for v in &mut self.strings {
            if v.live {
                v.step(&mut out)
            }
        }
        out
    }
}
