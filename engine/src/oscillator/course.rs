//! Two polarizations of one string. Hammer position and damping are
//! specified in the score; the audio thread advances only rotations.
use super::{Mode, Model};
use std::f32::consts::PI;
pub(super) const MODES: usize = 20;

#[derive(Clone, Copy, Default)]
pub struct Contact {
    pub point: f32,
    pub force: f32,
    pub edge: f32,
    pub phase: f32,
}
impl Contact {
    pub const NONE: Self = Self {
        point: 0.,
        force: 0.,
        edge: 0.,
        phase: 0.,
    };
    pub(super) fn strike(self, model: Model, frequency: f32, rate: f32, pan: f32) -> [Mode; MODES] {
        let angle = PI * self.point;
        let projection = angle.sin().recip();
        let press = self.force;
        let edge = self.edge;
        let metal = match model {
            Model::Plectrum => 1.,
            Model::Bridge => 0.56,
            _ => 0.25,
        };
        let b = (0.000061 + metal * 0.000033) * (frequency / 180.).min(2.);
        let length = 0.48 + 0.18 * press + 0.14 * edge;
        // A travelling wave and its phase-reversed reflection excite
        // different partials. Local displacement vanishes at each node.
        std::array::from_fn(|index| {
            let n = (index + 1) as f32;
            let ratio = n * (1. + b * (n * n - 1.)).sqrt();
            let hz = frequency * ratio;
            if hz > rate * 0.41 {
                return Mode::default();
            }
            let bow = (angle * n).sin() * projection;
            let slope = (n * (1. + 0.024 * (n - 1.))).recip();
            let comb = (0.09 + 0.31 * metal + 0.16 * press) * edge;
            let harmonic = match index {
                0 => 1.,
                1 => 0.47 + 0.18 * edge,
                2 => 0.53 - 0.16 * edge,
                3 => 0.22 + 0.21 * edge,
                4 => 0.19 + 0.18 * edge,
                _ => {
                    let band = 1. / (1. + ((hz - 2280.) / 1250.).powi(2));
                    slope * (0.48 + comb * 2.47) * (1. + band * 0.35)
                }
            };
            let mode = if index == 0 {
                1.
            } else {
                let coupling = 0.26 + (0.52 + 0.33 * edge) * bow.abs().min(1.58);
                harmonic * coupling
            };
            let tau = length / (1. + (0.009 + 0.019 * (1. - edge)) * (n * n - 1.));
            let phase = self.phase * n
                + if index == 0 {
                    0.
                } else {
                    0.59 * (n * 1.39 + self.point * 6.).sin() + 0.83 * pan * (n * 0.87 - 0.64).sin()
                };
            let sign = if bow < 0. { -1. } else { 1. };
            Mode::new(hz, tau, sign * mode * 0.64, rate).phased(phase)
        })
    }
}
