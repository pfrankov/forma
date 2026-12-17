//! The score writes intent, never coefficients. Track filters act on all
//! notes of one family. The stereo master follows the room and the echo.
use crate::{
    dsp::Filter,
    stage::{PLAYERS, Part, Tracks},
    synth::Frame,
};
use std::f32::consts::PI;

#[derive(Default, Clone, Copy)]
pub struct Cues {
    pub light: f32,
    pub distance: f32,
    pub focus: f32,
    pub sweep: f32,
}

/// A single score currently owns the buses. Its curves can decay into
/// the next score without being reinterpreted as that score's controls.
#[derive(Clone, Copy)]
pub enum Program {
    Acoustic,
    Pulse(Cues),
    Neon(Cues),
}

#[derive(Default, Clone, Copy)]
pub struct Curve {
    hz: f32,
    roll: f32,
    bell: f32,
}
impl Curve {
    fn lowpass(hz: f32, roll: f32) -> Self {
        Self { hz, roll, bell: 0. }
    }
    fn bell(hz: f32, bell: f32) -> Self {
        Self { hz, bell, roll: 0. }
    }
}

// One independent integrator pair for each side. Coefficients have
// bounded targets and a continuous trajectory, even on short callbacks.
#[derive(Default, Clone, Copy)]
struct Stereo {
    filters: [Filter; 2],
    now: [f32; 3],
    delta: [f32; 3],
    active: bool,
}
impl Stereo {
    fn prepare(&mut self, curve: Curve, rate: f32, frames: usize, speed: f32) {
        let bypass = curve.roll == 0. && curve.bell == 0.;
        if bypass && self.now[1].abs() + self.now[2].abs() < 1e-5 {
            if self.active {
                *self = Self::default();
            }
            return;
        }
        let cutoff = if bypass {
            self.now[0]
        } else {
            (PI * curve.hz.clamp(45., rate * 0.37) / rate).tan()
        };
        let goal = [
            cutoff,
            curve.roll.clamp(0., 1.),
            curve.bell.clamp(-0.82, 0.67),
        ];
        if !self.active {
            self.now[0] = cutoff;
            self.active = true;
        }
        let frames = frames.max(1) as f32;
        let change = (1. - (-frames / (rate * speed)).exp()) / frames;
        self.delta = std::array::from_fn(|i| (goal[i] - self.now[i]) * change);
    }
    #[inline]
    fn move_curve(&mut self) {
        for (n, d) in self.now.iter_mut().zip(self.delta) {
            *n += d;
        }
    }

    #[inline]
    fn apply(&mut self, frame: &mut Frame) {
        if !self.active {
            return;
        }
        self.move_curve();
        let [g, roll, bell] = self.now;
        for (x, f) in frame.iter_mut().zip(&mut self.filters) {
            let (low, band) = f.split(*x, g, 1.36);
            *x += roll * (low - *x) + bell * band;
        }
    }
}

#[derive(Default)]
pub struct Console {
    tracks: [Stereo; PLAYERS],
    master: Stereo,
    live: bool,
}
impl Console {
    #[inline]
    pub fn advance_curves(&mut self) {
        if self.live {
            for track in &mut self.tracks {
                if track.active {
                    track.move_curve();
                }
            }
        }
        if self.master.active {
            self.master.move_curve();
        }
    }
    pub fn describe(&self, rate: f32, out: &mut [crate::trace::Channel; 9]) {
        let (sources, master) = out.split_at_mut(8);
        for (ch, s) in sources
            .iter_mut()
            .zip(&self.tracks)
            .chain([(&mut master[0], &self.master)])
        {
            ch.cut = s.now[0].atan() * rate / PI;
            ch.roll = s.now[1];
            ch.bell = s.now[2];
        }
    }
    pub fn update(&mut self, program: Program, rate: f32, frames: usize) {
        let mut track = [Curve::default(); PLAYERS];
        let master = match program {
            Program::Acoustic => Curve::default(),
            Program::Neon(Cues {
                light,
                distance,
                focus,
                ..
            }) => {
                track[Part::Bow as usize] = Curve::bell(365. + light * 395., -0.10 - 0.34 * focus);
                track[Part::Keys as usize] = Curve::lowpass(5200. + 6370. * light, 0.39);
                track[Part::Pluck as usize] = Curve::lowpass(1930. + 4100. * light, 0.61);
                Curve::lowpass(7800. - distance * 6350., 0.14 + 0.53 * distance)
            }
            Program::Pulse(Cues {
                light,
                focus,
                sweep,
                ..
            }) => {
                track[Part::Pluck as usize] =
                    Curve::lowpass(1860. + 3310. * light, 0.54 + 0.30 * sweep);
                track[Part::Keys as usize] = Curve::bell(
                    615. + (1620. + 1260. * focus) * light,
                    0.28 * light - 0.15 - 0.38 * sweep + focus * (0.45 * light - 0.15),
                );
                track[Part::Kit as usize] =
                    Curve::lowpass(12500. - 7800. * sweep, 0.14 + 0.43 * sweep);
                track[Part::Bass as usize] = Curve::bell(170. + 175. * light, 0.084 - 0.16 * sweep);
                Curve::lowpass(11300. - 9750. * sweep, 0.09 + 0.61 * sweep)
            }
        };
        self.master.prepare(master, rate, frames, 0.48);
        self.live = false;
        for (strip, curve) in self.tracks.iter_mut().zip(track) {
            strip.prepare(curve, rate, frames, 0.13);
            self.live |= strip.active;
        }
    }
    #[inline]
    pub fn tracks(&mut self, stems: &mut Tracks) {
        if self.live {
            for (filter, audio) in self.tracks.iter_mut().zip(stems) {
                filter.apply(audio);
            }
        }
    }
    #[inline]
    pub fn master(&mut self, mix: &mut Frame) {
        self.master.apply(mix);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_is_exact_and_track_state_does_not_leak() {
        let mut bus = Console::default();
        let mut tracks = Tracks::default();
        tracks[Part::Pluck as usize] = [0.42, -0.23];
        tracks[Part::Bass as usize] = [0.12, 0.1];
        let expected = tracks;
        bus.update(Program::Acoustic, 48000., 128);
        bus.tracks(&mut tracks);
        assert_eq!(tracks, expected);
        bus.update(
            Program::Neon(Cues {
                focus: 1.,
                ..Cues::default()
            }),
            48000.,
            128,
        );
        bus.tracks(&mut tracks);
        assert_ne!(tracks[Part::Pluck as usize], expected[Part::Pluck as usize]);
        for p in [
            Part::Bass,
            Part::Kit,
            Part::Keys,
            Part::Wood,
            Part::Bow,
            Part::Mist,
        ] {
            assert_eq!(tracks[p as usize], expected[p as usize]);
        }
    }

    fn energy(hz: f32, depth: f32, rate: f32) -> f32 {
        let mut bus = Console::default();
        let mut sum = 0.;
        for i in 0..(rate * 3.5) as usize {
            if i % 128 == 0 {
                bus.update(
                    Program::Neon(Cues {
                        distance: depth,
                        ..Default::default()
                    }),
                    rate,
                    128,
                );
            }
            let x = 0.2 * (2. * PI * hz * i as f32 / rate).sin();
            let mut frame = [x, 0.];
            bus.master(&mut frame);
            assert_eq!(frame[1], 0.);
            if i > rate as usize * 3 {
                sum += frame[0].powi(2);
            }
        }
        sum
    }
    #[test]
    fn distant_section_recedes_in_the_highs_and_keeps_the_fundamental() {
        for rate in [44100., 48000., 96000.] {
            let low = energy(58., 1., rate) / energy(58., 0., rate);
            let high = energy(7600., 1., rate) / energy(7600., 0., rate);
            assert!((0.97..1.03).contains(&low), "{low}");
            assert!(high < 0.25, "{high}");
        }
    }
    #[test]
    fn narrow_and_wide_callback_sizes_carry_state_through_quick_changes() {
        let mut bus = Console::default();
        let mut i = 0;
        for block in 0..9000 {
            let count = [1, 7, 64, 95, 128][block % 5];
            let pulse = (block / 61 % 2) as f32;
            let cues = Cues {
                light: pulse,
                distance: 1. - pulse,
                focus: 1.,
                sweep: pulse,
            };
            bus.update(
                if pulse > 0. {
                    Program::Pulse(cues)
                } else {
                    Program::Neon(cues)
                },
                44100.,
                count,
            );
            for _ in 0..count {
                let mut pair = [
                    0.18 * (i as f32 * 0.063).sin(),
                    0.1 * (i as f32 * 0.31).cos(),
                ];
                bus.master(&mut pair);
                assert!(pair.iter().all(|x| x.is_finite() && x.abs() < 0.35));
                i += 1;
            }
        }
    }
}
