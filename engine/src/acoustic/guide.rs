//! Travelling displacement of a plucked string, folded into a single
//! round-trip line. An odd extension enforces fixed ends. Each reflection
//! removes more energy from high frequencies than from the fundamental.
use crate::synth::{Wave, pole};

#[derive(Default)]
pub(crate) struct Guide {
    ring: Box<[f32]>,
    pos: usize,
    len: usize,
    fraction: f32,
    filter: f32,
    tail: f32,
    previous: f32,
    near: usize,
    edge: f32,
    moving: f32,
    smooth: f32,
    scale: f32,
    loss: f32,
}
impl Guide {
    pub fn new(rate: f32) -> Self {
        Self {
            ring: vec![0.; (rate / 68.).ceil() as usize + 2].into_boxed_slice(),
            ..Self::default()
        }
    }
    fn lift(x: f32, point: f32, width: f32) -> f32 {
        // A fingertip displaces a short segment, rounding the apex.
        let side = if x < 0.5 { 1. } else { -1. };
        let along = 1. - (x * 2. - 1.).abs();
        let a = along / point;
        let b = (1. - along) / (1. - point);
        let soft = ((width - (a - b).abs()).max(0.) / width).powi(2);
        side * (a.min(b) - 0.25 * width * soft)
    }
    pub fn excite(&mut self, w: &Wave, hz: f32, point: f32, hard: f32, ring: f32, harp: bool) {
        self.filter = pole(
            if harp {
                4190. + 1800. * hard
            } else {
                2720. + 2110. * hard
            },
            w.rate,
        );
        self.loss = (-1. / (hz * (0.48 + 0.71 * ring))).exp();
        let round_trip = w.rate / hz;
        let length =
            (round_trip - (1. - self.filter) / self.filter).clamp(3., (self.ring.len() - 1) as f32);
        self.len = length as usize;
        self.fraction = length - self.len as f32;
        self.pos = 0;
        self.previous = 0.;
        self.tail = 0.;
        self.edge = 1.;
        self.moving = 0.;
        self.near = (round_trip * (if harp { 0.147 } else { 0.090 })).max(1.) as usize;
        self.smooth = pole(117. + 571. * hard, w.rate);
        let width = 0.070 + 0.17 * (1. - hard);
        let scale = 1. / length;
        for (k, y) in self.ring[..self.len].iter_mut().enumerate() {
            *y = Self::lift(k as f32 * scale, point, width);
        }
        self.scale = 0.039 * round_trip;
    }
    pub fn damp(&mut self, hz: f32, seconds: f32) {
        self.loss = self.loss.min((-1. / (hz * seconds)).exp());
    }
    #[inline(always)]
    pub fn sample(&mut self) -> f32 {
        let i = self.pos;
        let mut body = i + self.near;
        if body >= self.len {
            body -= self.len;
        }
        let x = self.ring[i];
        let pickup = x - self.ring[body];
        let force = (x - self.previous) * self.scale;
        let arrived = x + self.fraction * (self.previous - x);
        self.tail += self.filter * (arrived - self.tail);
        self.ring[i] = self.tail * self.loss;
        self.previous = x;
        self.pos += 1;
        if self.pos == self.len {
            self.pos = 0;
        }
        self.edge -= self.smooth * self.edge;
        self.moving += self.smooth * (force - self.moving);
        (1. - self.edge) * (0.52 * pickup + 0.52 * force + 0.56 * self.moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_ends_hold_pitch_and_loss_drains_the_string() {
        for rate in [44100., 48000., 96000.] {
            let w = Wave::new(rate);
            for hz in [110., 220., 390., 784.] {
                let mut s = Guide::new(rate);
                s.excite(&w, hz, 0.21, 0.53, 0.47, false);
                let frames = rate as usize;
                let values: Vec<f32> = (0..frames).map(|_| s.sample()).collect();
                let rms =
                    |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
                let attack = &values[frames / 20..frames / 4];
                let late = &values[frames * 4 / 5..];
                assert!(rms(late) < 0.57 * rms(attack));
                let lag = (rate / hz).round() as usize;
                let error = attack
                    .iter()
                    .zip(&attack[lag..])
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
                    / attack.len() as f32;
                assert!(error.sqrt() < 0.18 * rms(attack), "{rate} {hz} {error}");
            }
        }
    }
}
