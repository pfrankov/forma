//! Short, overlapping pulses of bridge motion at string release. Each
//! excites both the back and the top plate. Their resonances stay at
//! fixed frequencies as the fingers change pitch.
use crate::acoustic::Mode;
use crate::synth::{Frame, Random};

#[derive(Default, Copy, Clone)]
pub struct Bridge {
    modes: [Mode; 10],
    force: [f32; 10],
    direction: [f32; 10],
}
impl Bridge {
    pub fn new(rate: f32, low: bool, hz: f32, player: &mut Random) -> Self {
        let bands = if low {
            [
                104., 174., 235., 348., 513., 719., 1068., 1640., 1980., 2580.,
            ]
        } else {
            [
                221., 365., 445., 519., 694., 965., 1370., 2090., 2620., 3230.,
            ]
        };
        let mut s = Self::default();
        let pressure = (205. / hz).sqrt().min(1.5);
        for (i, centre) in bands.into_iter().enumerate() {
            let resonance = centre * (1. + 0.041 * player.signed());
            let tau = 0.013 / (1. + 0.0007 * centre);
            let weight = [
                0.11, -0.23, 0.46, -0.61, 0.68, 0.83, -0.72, 0.89, -0.86, 0.56,
            ][i];
            s.modes[i] = Mode::new(resonance, tau, 0., rate);
            s.force[i] = pressure * weight * (0.87 + 0.17 * player.signed()) * 0.021;
            s.direction[i] = player.signed() * 0.52;
        }
        s
    }
    #[inline(always)]
    pub fn step(&mut self, release: f32) -> Frame {
        let mut mid = 0.;
        let mut side = 0.;
        for i in 0..self.modes.len() {
            let v = self.modes[i].step(release * self.force[i]);
            mid += v;
            side += v * self.direction[i];
        }
        [mid + side, mid - side]
    }
}
