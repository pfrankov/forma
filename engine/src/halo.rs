//! Live granular resynthesis. The only source is the current performance.
//! Read trajectories never intersect the write head. Each stereo grain has its
//! own register, direction, pitch drift, position, and bounded overlap.
use crate::synth::{Frame, Random, Wave, pole};

#[derive(Default, Clone, Copy)]
struct Grain {
    read: f64,
    step: f64,
    shift: f64,
    phase: f32,
    slope: f32,
    pan: f32,
    travel: f32,
    gain: f32,
    channel: usize,
}
const COUNT: usize = 16;
pub struct Halo {
    buffer: Box<[Frame]>,
    cursor: usize,
    voices: [Grain; COUNT],
    rng: Random,
    low: Frame,
    sub: Frame,
    quick: f32,
    body: f32,
    k1: f32,
    k2: f32,
    k3: f32,
    top: f32,
    floor: f32,
    rate: f32,
}

impl Halo {
    pub fn new(w: &Wave, seed: u32) -> Self {
        let n = (w.rate * 2.8).ceil() as usize;
        Self {
            buffer: vec![[0.; 2]; n].into_boxed_slice(),
            cursor: 0,
            voices: std::array::from_fn(|i| Grain {
                phase: 1.,
                slope: 1.,
                channel: i % 2,
                ..Default::default()
            }),
            rng: Random::new(seed ^ 0x743afe33),
            rate: w.rate,
            low: [0.; 2],
            sub: [0.; 2],
            top: pole(1410., w.rate),
            quick: 0.,
            body: 0.,
            k1: pole(94., w.rate),
            k2: pole(7.3, w.rate),
            k3: pole(1.65, w.rate),
            floor: pole(94., w.rate),
        }
    }
    #[inline]
    pub fn process(&mut self, input: Frame, sleep: f32, energy: f32) -> Frame {
        let n = self.buffer.len();
        let mut sum = [0., 0.];
        let magnitude = input[0].abs() + input[1].abs();
        self.quick += self.k1 * (magnitude - self.quick);
        let speed = if magnitude > self.body {
            self.k2
        } else {
            self.k3
        };
        self.body += speed * (magnitude - self.body);
        let sustain = (self.body / (self.quick + 0.00005)).clamp(0., 1.);
        let gain = sustain * sustain;
        for j in 0..2 {
            self.low[j] += (input[j] - self.low[j]) * self.top;
            self.sub[j] += (self.low[j] - self.sub[j]) * self.floor;
            let x = gain * (self.low[j] - self.sub[j]);
            // A little asymmetric saturation brings the moving inner voices
            // forward without adding an independent noise floor.
            self.buffer[self.cursor][j] = (x + 1.6 * x * x) / (1. + 18. * x * x);
        }
        let rng = &mut self.rng;
        for (i, g) in self.voices.iter_mut().enumerate() {
            if g.phase >= 1. {
                let reverse = i % 5 == 2;
                let oct = match i % 8 {
                    0 | 4 => 0.5,
                    1 | 3 | 5 => 2.,
                    _ => 1.,
                };
                let ratio = if reverse { -1. } else { oct };
                let span = (0.16 + 0.35 * rng.unit() + 0.14 * sleep) * (1. - 0.32 * energy);
                let lag = (0.08 + 0.71 * rng.unit() + span * (ratio - 1.0_f32).max(0.)) * self.rate;
                g.read = (self.cursor as f64 - lag as f64).rem_euclid(n as f64);
                g.step = (ratio * (1. + rng.signed() * (0.004 + energy * 0.004))) as f64;
                g.shift = (0.004 * rng.signed() / (span * self.rate)) as f64;
                g.slope = 1. / (span * self.rate);
                g.phase = 0.;
                g.pan = 0.81 * rng.signed();
                g.travel = (rng.signed() * 0.81 - g.pan) * g.slope;
                g.gain =
                    (0.26 + 0.10 * rng.unit()) * if ratio == 2. { 0.24 - sleep * 0.14 } else { 1. };
            }
            let a = g.read as usize;
            let b = if a + 1 == n { 0 } else { a + 1 };
            let frac = (g.read - a as f64) as f32;
            let u = self.buffer[a][g.channel];
            let x = u + (self.buffer[b][g.channel] - u) * frac;
            let hann = 4. * g.phase * (1. - g.phase);
            let y = x * g.gain * hann * hann;
            sum[0] += y * (0.75 + g.pan);
            sum[1] += y * (0.75 - g.pan);
            g.pan += g.travel;
            g.phase += g.slope;
            g.step += g.shift;
            g.read += g.step;
            if g.read >= n as f64 {
                g.read -= n as f64;
            }
            if g.read < 0. {
                g.read += n as f64;
            }
        }
        self.cursor += 1;
        if self.cursor == n {
            self.cursor = 0;
        }
        sum
    }
}
