//! Felt compression, the ridges under a fingertip and a key returning to
//! its stop. A finite set of sub-impacts drives short body resonances.
//! The random numbers set each motion once, never a stream of noise.
use super::{Mode, Touch};
use crate::synth::{Colour, Frame, Note, Random, Wave, decay};

#[derive(Clone, Copy, Default)]
pub(super) struct Contact {
    delay: u32,
    pub(super) count: u32,
    body: [Mode; 18],
    skew: [f32; 18],
    impacts: [(u32, f32); 16],
    index: usize,
    time: u32,
    pan: Frame,
    rise: f32,
    slope: f32,
    brightness: f32,
    support: usize,
    detail: u32,
    force: [f32; 10],
}
// A mechanical impulse excites more than just the pitch of the string.
// Below the first few overtones most of this energy is in modes of the
// box. A single persistent set of broad resonances identifies the same
// instrument between strokes. Frequencies are in Hz and decay in seconds.
// The contact point changes mode amplitudes, never the shape of the box.
type Structure = [(f32, f32, f32); 10];
const NYLON: Structure = [
    (96., 0.103, 0.31),
    (143., 0.044, -0.14),
    (185., 0.061, 0.82),
    (211., 0.036, -0.23),
    (258., 0.043, 0.27),
    (313., 0.036, -0.28),
    (347., 0.025, 0.16),
    (387., 0.029, 0.17),
    (419., 0.039, -0.19),
    (504., 0.018, 0.11),
];
const UPRIGHT: Structure = [
    (46., 0.107, 0.19),
    (90., 0.112, -0.26),
    (111., 0.094, 0.26),
    (131., 0.089, -0.21),
    (155., 0.076, 0.18),
    (183., 0.087, -0.23),
    (268., 0.053, 0.14),
    (359., 0.04, 0.21),
    (396., 0.043, -0.21),
    (415., 0.068, 0.23),
];
const GRAND: Structure = [
    (74., 0.054, -0.12),
    (114., 0.074, 0.18),
    (166., 0.061, -0.24),
    (229., 0.048, 0.17),
    (270., 0.102, -0.24),
    (316., 0.087, 0.19),
    (354., 0.061, -0.20),
    (375., 0.067, 0.26),
    (446., 0.079, -0.21),
    (491., 0.077, 0.14),
];
const HARP: Structure = [
    (137., 0.029, -0.13),
    (198., 0.034, 0.17),
    (265., 0.051, -0.16),
    (313., 0.083, 0.32),
    (342., 0.035, 0.12),
    (373., 0.053, -0.16),
    (400., 0.052, 0.45),
    (460., 0.037, -0.13),
    (548., 0.039, 0.11),
    (625., 0.042, 0.12),
];
impl Contact {
    pub(super) fn play(&mut self, n: &Note, w: &Wave, t: Touch, r: &mut Random, release: bool) {
        let hard = n.hardness(t);
        let pickup = n.stereo();
        let finger = matches!(n.colour, Colour::String);
        let key = matches!(n.colour, Colour::Piano | Colour::Grand | Colour::Tine);
        let (level, base, decay_time, edge) = match n.colour {
            Colour::Piano | Colour::Grand if release => (0.040, 95., 0.019, 0.27),
            Colour::Tine if release => (0.055, 118., 0.019, 0.24),
            Colour::String if release => (0.016, 157., 0.008, 0.66),
            Colour::String => (0.54, 161., 0.014, 0.94),
            Colour::Grand => (0.30, 104., 0.016, 0.41),
            Colour::Piano => (0.35, 124., 0.014, 0.43),
            Colour::Tine => (0.28, 139., 0.017, 0.53),
            Colour::Harp if release => (0.009, 119., 0.012, 0.18),
            Colour::Harp => (0.31, 152., 0.014, 0.42),
            Colour::Bass if release => (0.018, 87., 0.014, 0.15),
            Colour::Bass => (0.18, 106., 0.016, 0.60),
            #[cfg(test)]
            Colour::Wood => (0.20, 278., 0.011, 0.62),
            _ => return,
        };
        let box_modes = match n.colour {
            Colour::String => Some(&NYLON),
            Colour::Grand => Some(&GRAND),
            Colour::Piano => Some(&UPRIGHT),
            Colour::Harp => Some(&HARP),
            _ => None,
        };
        self.detail = (w.rate * 0.125) as u32;
        self.support = box_modes.map_or(0, |m| m.len());
        let amp = level * (0.57 + 0.76 * hard) * (0.75 + 0.39 * r.unit()) / (1. + 16. * n.rise);
        self.pan = pickup.map(|g| g * amp);
        self.time = 0;
        self.index = 0;
        self.delay = if release {
            0
        } else {
            ((n.delay - if finger { 0.009 } else { 0.004 }).max(0.) * w.rate) as u32
        };
        self.count = (w.rate
            * if self.support > 0 && !release {
                0.468
            } else {
                decay_time * 7. + 0.021
            }) as u32;
        self.slope = decay(0.00037 + 0.00044 * r.unit(), w.rate);
        self.rise = 1.;
        self.brightness = hard;
        let pitch = base * (0.931 + 0.14 * r.unit());
        for (i, m) in self.body.iter_mut().enumerate() {
            let p = i as f32;
            let hz = pitch * 1.249_f32.powf(p) * (1. + r.signed() * 0.075);
            let pass = if i < 5 { 1. } else { edge };
            let strength = (0.57 / (1. + 0.123 * p)) * (0.65 + 0.61 * r.unit()) * pass;
            let life = decay_time * (0.76 + 0.60 * r.unit()) / (1. + p * 0.12);
            let sign = if r.unit() < 0.5 { 1. } else { -1. };
            self.skew[i] = r.signed() * 0.43;
            *m = if let Some(&(frequency, tau, amplitude)) = box_modes.and_then(|m| m.get(i)) {
                let loading = 0.78 + 0.46 * r.unit();
                let sustain = if release {
                    0.23
                } else {
                    0.91 + 0.13 * t.sustain
                };
                self.skew[i] *= 0.36;
                self.force[i] = amplitude * loading;
                Mode::new(frequency, tau * sustain, self.force[i], w.rate)
            } else if hz < 0.396 * w.rate {
                Mode::new(hz, life, sign * strength, w.rate)
            } else {
                Mode::default()
            };
        }
        let mut time = 0.;
        for (i, event) in self.impacts.iter_mut().enumerate() {
            let p = i as f32 / 15.;
            let force = if i == 0 {
                1.
            } else if key && i == 9 {
                0.61
            } else {
                0.39 * r.signed() * (1. - p)
            };
            *event = ((time * w.rate) as u32, force);
            time += if finger {
                (0.00058 + 0.00123 * r.unit()) * (1. - 0.57 * p)
            } else {
                0.00041 + 0.0019 * r.unit()
            };
        }
    }
    #[inline]
    pub(super) fn tick(&mut self, out: &mut Frame) {
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        let mut pulse = 0.;
        if self.index < self.impacts.len() && self.time >= self.impacts[self.index].0 {
            pulse = self.impacts[self.index].1 * (0.68 + 0.51 * self.brightness);
            self.index += 1;
        }
        let n = if self.support > 0 && self.time > self.detail {
            self.support
        } else {
            self.body.len()
        };
        let mut center = 0.;
        let mut side = 0.;
        for (i, (m, width)) in self.body[..n].iter_mut().zip(self.skew).enumerate() {
            let drive = if i < self.support {
                pulse * self.force[i] * 0.31
            } else if i >= 6 {
                pulse * 0.089
            } else {
                pulse * 0.035
            };
            let v = m.step(drive);
            center += v;
            side += v * width;
        }
        let motion = (1. - self.rise) * (self.count as f32 / 640.).min(1.);
        out[0] += (center + side) * motion * self.pan[0];
        out[1] += (center - side) * motion * self.pan[1];
        self.rise *= self.slope;
        self.time += 1;
        self.count -= 1;
    }
}
