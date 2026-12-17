//! Independent resonators, a phase-modulated tine and a subtractive
//! pluck. One pitched gesture can be voiced by any of these instruments.
use super::Strike;
use crate::{
    acoustic::{Guide, Hammer, Mode, Touch},
    dsp::{Filter, Saturator, saw},
    synth::{Colour, Frame, Note, Random, Wave, decay},
};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Harp,
    Synth,
    Tine,
}
#[derive(Clone, Copy)]
struct Patch {
    attack: f32,
    decay: f32,
    tail: f32,
    closed: f32,
    opening: f32,
    filter_time: f32,
    damping: f32,
    drive: f32,
    trim: f32,
}
impl Sound {
    pub const ALL: [Self; 3] = [Self::Harp, Self::Synth, Self::Tine];
    fn patch(self) -> Patch {
        match self {
            Self::Harp => Patch {
                attack: 0.0035,
                decay: 0.84,
                tail: 0.29,
                closed: 2.53,
                opening: 6740.,
                filter_time: 0.12,
                damping: 1.32,
                drive: 0.42,
                trim: 1.74,
            },
            Self::Synth => Patch {
                attack: 0.0048,
                decay: 0.265,
                tail: 0.165,
                closed: 1.08,
                opening: 5710.,
                filter_time: 0.068,
                damping: 1.16,
                drive: 0.71,
                trim: 1.72,
            },
            Self::Tine => Patch {
                attack: 0.0036,
                decay: 0.87,
                tail: 0.36,
                closed: 2.10,
                opening: 3710.,
                filter_time: 0.23,
                damping: 1.41,
                drive: 0.34,
                trim: 0.68,
            },
        }
    }
}

enum Source {
    Harp([Mode; 12]),
    Synth {
        phase: [f32; 3],
        speed: [f32; 3],
        width: f32,
        drift: f32,
    },
    Tine {
        key: Hammer,
        phase: [u32; 4],
        speed: [u32; 4],
        index: f32,
        damping: f32,
    },
}

impl Source {
    fn start(
        sound: Sound,
        f: f32,
        n: Strike,
        w: &Wave,
        r: &mut Random,
        guide: &mut Guide,
        tone: crate::timbre::Colour,
    ) -> Self {
        match sound {
            Sound::Harp => {
                let contact = 0.154 + 0.079 * tone.point + 0.066 * r.unit();
                guide.excite(
                    w,
                    f,
                    contact,
                    0.31 + 0.64 * n.velocity,
                    0.41 + 0.28 * r.unit(),
                    true,
                );
                let stretch = 0.000021 + 0.000027 * r.unit();
                let life = 0.98 + 0.24 * r.signed() + 0.21 * tone.ring;
                Self::Harp(std::array::from_fn(|i| {
                    let h = 1. + i as f32;
                    let hz = f * h * (1. + stretch * h * h).sqrt();
                    let loss = life / (1. + 0.096 * h * h);
                    let gain = if hz < w.rate * 0.41 {
                        (PI * h * contact).sin() * (0.64 + 0.43 * n.velocity)
                            / h.powf(1.04 + 0.42 * (1. - n.colour))
                    } else {
                        0.
                    };
                    Mode::new(hz.min(w.rate * 0.42), loss, gain, w.rate)
                }))
            }
            Sound::Synth => {
                let delta = 0.0024 + 0.002 * r.unit() + 0.0015 * tone.point;
                Self::Synth {
                    phase: [0., r.unit(), 0.25],
                    speed: [f / w.rate, (1. + delta) * f / w.rate, 2.001 * f / w.rate],
                    width: 0.28 + 0.22 * r.unit() + 0.17 * tone.point,
                    drift: decay(0.19, w.rate),
                }
            }
            Sound::Tine => {
                let f2 = f * (1. + 0.0021 * r.signed());
                let mut key = Hammer::default();
                key.excite(
                    &Note {
                        gate: None,
                        midi: n.pitch,
                        colour: Colour::Tine,
                        velocity: n.velocity,
                        gain: 1.,
                        pan: 0.,
                        rise: 0.021,
                        fall: 0.73,
                        tone: n.colour,
                        delay: 0.,
                    },
                    w,
                    Touch {
                        strike: 0.58,
                        metal: 0.57,
                        sustain: 0.76,
                    },
                    r,
                );
                Self::Tine {
                    key,
                    phase: [0, 0, 0x0c000000, 0],
                    speed: [f, 2.001 * f, f2, 3.004 * f2].map(|v| w.delta(v)),
                    index: (0.33 + 1.44 * n.velocity) * (1. + 0.43 * tone.edge),
                    damping: decay(0.078 + 0.041 * r.unit(), w.rate),
                }
            }
        }
    }
    #[inline]
    fn sample(&mut self, w: &Wave, guide: &mut Guide) -> (f32, f32) {
        match self {
            Self::Harp(modes) => {
                let body: f32 = modes.iter_mut().map(|m| m.step(0.)).sum();
                let bridge = guide.sample();
                (0.71 * body + 0.61 * bridge, 0.13 * bridge - 0.07 * body)
            }
            Self::Synth {
                phase,
                speed,
                width,
                drift,
            } => {
                for (p, inc) in phase.iter_mut().zip(*speed) {
                    *p += inc;
                    if *p >= 1. {
                        *p -= 1.;
                    }
                }
                let [p, q, sub] = *phase;
                *width = 0.18 + (*width - 0.18) * *drift;
                let pulse = saw((q + *width).fract(), speed[1]) - saw(q, speed[1]);
                let reed = saw(p, speed[0]);
                (
                    0.65 * reed - 0.31 * pulse + 0.28 * (1. - 4. * (sub - 0.5).abs()),
                    0.14 * (reed + 0.52 * pulse),
                )
            }
            Self::Tine {
                key,
                phase,
                speed,
                index,
                damping,
            } => {
                for (p, inc) in phase.iter_mut().zip(*speed) {
                    *p = p.wrapping_add(inc);
                }
                let [p, q, r, s] = *phase;
                let bend = (*index * (0.69 * w.sin(q) + 0.19 * w.sin(s)) * 683565248.) as i32;
                *index *= *damping;
                let mut pickup = [0.; 2];
                key.sample(&mut pickup);
                let fm = 0.61 * w.sin(p.wrapping_add_signed(bend))
                    + 0.39 * w.sin(r)
                    + 0.23 * w.sin(q)
                    + 0.096 * w.sin(s);
                (
                    0.45 * fm + 0.74 * (pickup[0] + pickup[1]),
                    0.53 * (pickup[0] - pickup[1]),
                )
            }
        }
    }
}

struct Voice {
    pending: crate::release::DamperTime,
    source: Source,
    filter: Filter,
    side: Filter,
    shape: Saturator,
    pitch: i32,
    env: f32,
    gate: u32,
    count: u32,
    onset: f32,
    rise: f32,
    fall: f32,
    release: f32,
    base: f32,
    open: f32,
    close: f32,
    damp: f32,
    pan: Frame,
}
impl Voice {
    fn strike(
        sound: Sound,
        n: Strike,
        w: &Wave,
        r: &mut Random,
        guide: &mut Guide,
        tone: crate::timbre::Colour,
    ) -> Self {
        let mut patch = sound.patch();
        patch.opening *= 1. + 0.46 * tone.brightness;
        patch.attack *= 1. + 0.6 * tone.rise;
        patch.filter_time *= 1. + 0.4 * tone.ring;
        patch.decay *= 1. + 0.32 * tone.ring;
        patch.tail *= 1. + 0.25 * tone.ring;
        let hz = 440. * 2_f32.powf((n.pitch as f32 - 69.) / 12.);
        let f = hz * (1. + 0.0008 * r.signed());
        let source = Source::start(sound, f, n, w, r, guide, tone);
        let tail = patch.tail * (1. + 0.12 * r.signed());
        let note = n.pitch;
        let register = 2f32.powf((65 - note) as f32 * 0.018);
        Self {
            source,
            pending: Default::default(),
            filter: Filter::default(),
            side: Filter::default(),
            shape: Saturator::new(patch.drive, 0.08),
            pitch: note,
            env: n.level * patch.trim * register,
            gate: (w.rate * n.seconds) as u32,
            count: (w.rate * (n.seconds + 5. * tail)) as u32,
            onset: 1.,
            rise: decay(
                patch.attack * (1.34 - 0.52 * n.velocity + 0.07 * r.signed()),
                w.rate,
            ),
            fall: decay(patch.decay, w.rate),
            release: decay(tail, w.rate),
            base: PI * (135. + f * patch.closed) / w.rate,
            open: PI * n.colour.powi(2) * patch.opening * (1. + 0.08 * r.signed()) / w.rate,
            close: decay(patch.filter_time, w.rate),
            damp: patch.damping,
            pan: [(1. - n.pan).sqrt(), (1. + n.pan).sqrt()],
        }
    }
    #[inline]
    fn play(&mut self, w: &Wave, out: &mut Frame, guide: &mut Guide) {
        self.pending.apply(&mut self.release);
        let (wave, side) = self.source.sample(w, guide);
        let filtered = self.filter.low(wave, self.base + self.open, self.damp);
        let level = (1. - self.onset) * self.env * (self.count as f32 / 360.).min(1.);
        let x = self.shape.run(filtered) * level;
        let d = self.side.low(side, self.base + self.open, 1.4) * level;
        out[0] += self.pan[0] * (x + d);
        out[1] += self.pan[1] * (x - d);
        self.open *= self.close;
        self.onset *= self.rise;
        if self.gate > 0 {
            self.gate -= 1;
            self.env *= self.fall;
        } else {
            self.env *= self.release;
        }
        self.count -= 1;
    }
}

pub struct Figures {
    active: [Option<Voice>; 8],
    strings: [Guide; 8],
    count: usize,
    player: Random,
}
impl Figures {
    pub fn new(seed: u32, rate: f32) -> Self {
        Self {
            strings: std::array::from_fn(|_| Guide::new(rate)),
            active: std::array::from_fn(|_| None),
            count: 0,
            player: Random::new(seed ^ 0x64a56a12),
        }
    }
    pub fn yield_to(&mut self, onset: crate::release::Onset, rate: f32) -> u32 {
        let mut shortened = 0;
        for v in self.active[..self.count].iter_mut().flatten() {
            if let Some(tau) = onset.against(v.pitch) {
                let delay = onset.after(rate);
                let cut = decay(tau, rate);
                if v.gate > delay || v.release > cut {
                    v.gate = v.gate.min(delay);
                    v.pending.schedule(delay, cut);
                    v.count = v.count.min(delay + (tau * 7.4 * rate) as u32);
                    shortened += 1;
                }
            }
        }
        shortened
    }
    pub fn note(&mut self, sound: Sound, n: Strike, w: &Wave, tone: crate::timbre::Colour) -> bool {
        // At most one attack per step. If a new score exceeds the
        // polyphony budget, keep existing releases and omit this ornament.
        if let Some(v) = self.active.get_mut(self.count) {
            *v = Some(Voice::strike(
                sound,
                n,
                w,
                &mut self.player,
                &mut self.strings[self.count],
                tone,
            ));
            self.count += 1;
            return true;
        }
        false
    }
    pub fn damp(&mut self, mask: u16, w: &Wave) {
        let fast = decay(0.094, w.rate);
        for v in self.active[..self.count].iter_mut().flatten() {
            if mask & crate::harmony::bit(v.pitch) == 0 {
                v.gate = 0;
                v.release = v.release.min(fast);
                v.count = v.count.min((0.55 * w.rate) as u32);
            }
        }
    }
    #[inline]
    pub fn tick(&mut self, w: &Wave) -> Frame {
        let mut output = [0.; 2];
        let mut i = 0;
        while i < self.count {
            let v = self.active[i].as_mut().unwrap();
            v.play(w, &mut output, &mut self.strings[i]);
            if v.count == 0 {
                self.count -= 1;
                self.active.swap(i, self.count);
                self.strings.swap(i, self.count);
                self.active[self.count] = None;
            } else {
                i += 1;
            }
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{neon::Neon, score::Mix};
    // Optional dry takes are interleaved stereo f32, 48 kHz. No device.
    #[test]
    fn one_phrase_three_distinct_performers() {
        use std::{fs, path::PathBuf};
        let w = Wave::new(48000.);
        let seed = 782357;
        let mut score = Neon::new(seed, 39);
        let mix = Mix {
            neon: 1.,
            bpm: 50.,
            light: 0.57,
            energy: 0.37,
            ..Mix::default()
        };
        let mut performers = Sound::ALL.map(|_| Figures::new(seed, w.rate));
        let mut takes: [Vec<f32>; 3] = std::array::from_fn(|_| Vec::new());
        let mut attacks = 0;
        for pulse in 0..(16 * 6) {
            let events = score.step((pulse % 16) as u8, 39, mix);
            if pulse < 48 {
                continue;
            }
            if let Some((_, n)) = events.figure {
                for (performer, sound) in performers.iter_mut().zip(Sound::ALL) {
                    performer.note(sound, n, &w, Default::default());
                }
                attacks += 1;
            }
            for _ in 0..14400 {
                for (performer, take) in performers.iter_mut().zip(&mut takes) {
                    take.extend(performer.tick(&w));
                }
            }
        }
        assert!((4..=10).contains(&attacks));
        for (i, take) in takes.iter().enumerate() {
            let norm = take.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!(norm > 1. && take.iter().all(|v| v.abs() < 0.3));
            assert!(take.iter().rev().take(500).all(|&x| x == 0.));
            for other in takes.iter().take(i) {
                let dot = f32::abs(take.iter().zip(other).map(|(x, y)| x * y).sum::<f32>());
                let other_norm = other.iter().map(|v| v * v).sum::<f32>().sqrt();
                assert!(dot / (norm * other_norm) < 0.97);
            }
            if let Some(dir) = std::env::var_os("FORMA_FIGURE_DIR") {
                let bytes: Vec<u8> = take.iter().flat_map(|v| v.to_le_bytes()).collect();
                fs::write(PathBuf::from(dir).join(format!("figure-{i}.raw")), bytes).unwrap();
            }
        }
    }
}
