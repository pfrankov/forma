//! Band-limited, phase-coherent spectra calculated at startup. Each
//! musician can move continuously between fingerboard and bridge, with
//! body resonances in Hz independent of the played pitch.
use crate::synth::Colour;
use std::f32::consts::TAU;
const POINTS: usize = 512;
const STRIDE: usize = POINTS + 1;
const BANDS: usize = 26;
const LOW: i32 = 30;
const FAMILIES: usize = 2;
const STATES: usize = 5;

pub struct Spectra {
    waves: Box<[f32]>,
}
impl Spectra {
    pub fn new(rate: f32) -> Self {
        let mut waves = vec![0.; FAMILIES * BANDS * STATES * STRIDE].into_boxed_slice();
        for (i, table) in waves.as_chunks_mut::<STRIDE>().0.iter_mut().enumerate() {
            let root =
                440. * 2.0f32.powf((LOW as f32 + (i / STATES % BANDS) as f32 * 2. - 69.) / 12.);
            let viola = i / (STATES * BANDS) == 0;
            let pitch = LOW + (i / STATES % BANDS) as i32 * 2;
            let index = i % STATES;
            let shape = [0.22, 0.15, 0.35, 0.71, 1.][index];
            let model =
                crate::acoustic::resonance::bow_curve(viola, pitch, shape, [0, 2, 1, 2, 1][index]);
            let cutoff = if viola {
                3390. + shape * 1950.
            } else {
                2430. + shape * 2110.
            };
            for (j, intensity) in model.into_iter().enumerate() {
                let n = j + 1;
                let h = n as f32;
                let hz = root * h;
                if hz > rate * 0.39 / 1.15 {
                    break;
                }
                let place = [0.23, 0.31, 0.19, 0.13, 0.093][index];
                let contact = 0.59 + 0.41 * (h * std::f32::consts::PI * place).sin().abs();
                let stick = (0.81 + 0.36 * shape) / (h + 0.087 * h * h);
                // The bridge and front plate radiate a broad upper band,
                // especially as the player moves close to the bridge.
                let hill = if viola { 2680. } else { 2160. };
                let width = if viola { 1070. } else { 970. };
                let bridge = 1. + (0.16 + 0.43 * shape) / (1. + ((hz - hill) / width).powi(2));
                let bow = bridge
                    * if n == 1 {
                        if viola { 0.68 } else { 0.93 }
                    } else {
                        1.06
                    };
                let amp = (intensity * 0.93 + (0.25 + 0.11 * shape) * stick) * contact * bow
                    / (1. + (hz / cutoff).powi(4)).sqrt();
                let phase = 1.74 * (2.72 * h + 0.0044 * hz).sin()
                    + 0.47 * (0.0173 * hz).sin()
                    + 0.32 * (h * index as f32 * 0.43).sin();
                if amp.abs() < 0.0003 {
                    continue;
                }
                let (mut a, mut b) = (phase as f64).sin_cos();
                let (s, c) = (TAU as f64 * n as f64 / POINTS as f64).sin_cos();
                for x in &mut table[..POINTS] {
                    *x += a as f32 * amp;
                    (a, b) = (a * c + b * s, b * c - a * s);
                }
            }
            let rms = (table[..POINTS].iter().map(|x| x * x).sum::<f32>() / POINTS as f32).sqrt();
            for x in &mut table[..POINTS] {
                *x *= 0.72 / rms.max(0.001);
            }
            table[POINTS] = table[0];
        }
        Self { waves }
    }
    pub fn index(midi: i32, colour: Colour) -> usize {
        let family = match colour {
            Colour::Air => 0,
            Colour::Felt => 1,
            _ => unreachable!(),
        };
        let band = ((midi - LOW + 1) / 2).clamp(0, BANDS as i32 - 1) as usize;
        (family * BANDS + band) * STATES * STRIDE
    }
    #[inline(always)]
    pub fn sample(&self, index: usize, p: u32, opening: f32) -> f32 {
        let position = opening * 3.9999;
        let shape = position.fract();
        let i = index + (position as usize) * STRIDE + (p >> 23) as usize;
        let j = i + STRIDE;
        let t = (p & 0x7fffff) as f32 * (1. / 8388608.);
        let a = self.waves[i] + t * (self.waves[i + 1] - self.waves[i]);
        let b = self.waves[j] + t * (self.waves[j + 1] - self.waves[j]);
        a + shape * (b - a)
    }
}
