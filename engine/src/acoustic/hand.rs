//! Fingerboard state for a six-string guitar in standard tuning. A new
//! note may let a neighbouring string ring, but not the very same string.
use super::{Note, Random};

const OPEN: [i32; 6] = [40, 45, 50, 55, 59, 64];

#[derive(Default, Copy, Clone, Debug)]
pub(super) struct Pluck {
    pub lane: usize,
    pub point: f32,
    pub edge: f32,
    pub open: bool,
    pub length: f32,
}

impl Pluck {
    // Different polarisations lose energy to the top plate at different
    // rates. The transverse component carries the initial displacement,
    // the quieter component survives a light finger stop. Units: seconds.
    pub fn radiation(self, midi: i32, ring: f32) -> (f32, f32) {
        let register = 2.0_f32.powf((64 - midi) as f32 / 23.);
        let length = register * self.length * (1. + 0.25 * ring);
        let main = (0.39 * length).clamp(0.16, 0.82);
        let weight = (0.35 + 0.31 * self.point - self.edge).clamp(0.28, 0.64);
        (main, weight)
    }
}

pub(super) struct Hand {
    fret: i32,
    last: [Option<(u64, i32)>; 6],
    index: bool,
    position: f32,
    player: Random,
}
impl Hand {
    pub fn new(seed: u32) -> Self {
        Self {
            fret: 3,
            last: [None; 6],
            index: false,
            position: 0.23,
            player: Random::new(seed ^ 0xe4b11),
        }
    }
    pub fn choose(&mut self, n: &Note, clock: u64, rate: f32) -> Pluck {
        let now = clock + (n.delay * rate) as u64;
        let mut best = (f32::INFINITY, 0, 0);
        for (lane, base) in OPEN.into_iter().enumerate() {
            let fret = n.midi - base;
            if !(0..=20).contains(&fret) {
                continue;
            }
            let travel = if fret == 0 {
                0.35
            } else {
                (self.fret - fret).abs() as f32 * 0.54 + fret as f32 * 0.21
            };
            let occupancy = match self.last[lane] {
                Some((t, pitch)) if now.saturating_sub(t) < (0.44 * rate) as u64 => {
                    if pitch == n.midi { -1.6 } else { 3.3 }
                }
                _ => 0.,
            };
            let cost = travel + occupancy + self.player.unit() * 0.33;
            if cost < best.0 {
                best = (cost, lane, fret)
            }
        }
        let (_, lane, fret) = best;
        self.last[lane] = Some((now, n.midi));
        if fret != 0 {
            self.fret = fret
        }
        self.index = !self.index;
        let angle = if self.index { -1. } else { 1. };
        // Moving up the neck shortens the speaking length. An almost
        // stationary right hand is now closer to the string's midpoint.
        self.position +=
            0.32 * (0.29 - 0.098 * n.velocity - self.position) + 0.023 * self.player.signed();
        let ratio = 2.0_f32.powf(fret as f32 / 12.);
        Pluck {
            lane,
            open: fret == 0,
            point: (self.position * ratio + angle * 0.018 + 0.009 * self.player.signed())
                .clamp(0.125, 0.44),
            edge: angle * 0.063 + 0.031 * self.player.signed(),
            length: if fret == 0 {
                1.19
            } else {
                1.02 - 0.011 * fret as f32
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::Colour;
    #[test]
    fn an_open_string_can_ring_beside_a_held_note() {
        let mut p = Hand::new(123);
        let mut n = Note {
            gate: None,
            midi: 60,
            velocity: 0.5,
            colour: Colour::String,
            gain: 0.12,
            pan: 0.,
            rise: 0.02,
            fall: 0.5,
            tone: 0.6,
            delay: 0.,
        };
        let first = p.choose(&n, 0, 48000.);
        let repeated = p.choose(&n, 1600, 48000.);
        assert_eq!(first.lane, repeated.lane);
        assert!(first.edge * repeated.edge < 0.);
        n.midi = 64;
        let third = p.choose(&n, 8000, 48000.);
        assert_ne!(first.lane, third.lane);
        assert!(third.open);
    }
}
