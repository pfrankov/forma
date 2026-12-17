//! Drops excite short, slightly rising damped modes. Distinct radii in
//! the same eddy share a position. The quieter water behind them has its
//! own speed and stereo width. No recorded water or loop.
use crate::synth::{Frame, Random, Wave, decay, pole};

#[derive(Clone, Copy, Default)]
struct Bubble {
    gain: Frame,
    life: u32,
    phase: u32,
    delta: f32,
    climb: f32,
    level: f32,
    loss: f32,
    onset: f32,
    rise: f32,
}

pub(super) struct Water {
    bubbles: [Bubble; 24],
    live: usize,
    rng: Random,
    rate: f32,
    flow: f32,
    pressure: f32,
    centre: f32,
    depth: f32,
    next: u32,
    burst: u8,
    stream: Frame,
    rock: Frame,
    high: f32,
    low: f32,
    noise: Random,
    hush: f32,
}

impl Water {
    pub(super) fn new(rate: f32, seed: u32) -> Self {
        Self {
            bubbles: [Bubble::default(); 24],
            live: 0,
            rng: Random::at(seed, 242, 13),
            noise: Random::at(seed, 487, 11),
            rate,
            flow: 0.,
            pressure: 0.,
            centre: 0.,
            depth: 0.,
            next: 1,
            burst: 0,
            stream: [0.; 2],
            rock: [0.; 2],
            high: pole(2610., rate),
            low: pole(631., rate),
            hush: 0.,
        }
    }
    pub(super) fn flow(&mut self, dt: f32, ripples: f32, foam: f32) {
        self.flow += ((ripples + 0.19 * foam) - self.flow) * pole(0.72, 1. / dt);
    }
    fn bubble(&mut self, w: &Wave) {
        let r = &mut self.rng;
        if self.burst == 0 {
            self.burst = 2 + (r.next() % 9) as u8;
            self.depth = 360. * (2.0_f32).powf(3.29 * r.unit());
            self.centre = r.signed() * 0.71;
            self.pressure = 0.42 + 0.53 * r.unit();
        }
        self.burst -= 1;
        let gap = if self.burst == 0 { 0.0075 } else { 0.00164 };
        self.next = (self.rate * gap * (0.18 + 1.77 * r.unit()) / (0.32 + 0.98 * self.flow)) as u32;
        if self.live == self.bubbles.len() {
            return;
        }
        let hz = (self.depth * (1. + r.signed() * 0.41)).clamp(310., 4260.);
        let duration = (7. + r.unit() * 7.) / hz.sqrt() / 83.;
        let end = duration * 5.5;
        let power = self.pressure * (0.34 + 0.66 * r.unit()) * (740. / hz).powf(0.07) * 0.00119;
        let pan = self.centre + 0.15 * r.signed();
        let delta = w.delta(hz) as f32;
        self.bubbles[self.live] = Bubble {
            gain: [power * (1. - pan), power * (1. + pan)],
            life: (w.rate * end) as u32,
            phase: 0,
            delta,
            climb: delta * (0.07 + 0.31 * r.unit()) / (end * w.rate),
            level: 1.,
            loss: decay(duration, w.rate),
            onset: 0.,
            rise: pole(675., w.rate),
        };
        self.live += 1;
    }
    #[inline]
    pub(super) fn next(&mut self, w: &Wave) -> Frame {
        if self.flow < 0.00001 && self.live == 0 {
            return [0.; 2];
        }
        if self.next == 0 {
            self.bubble(w)
        }
        self.next = self.next.saturating_sub(1);
        let mut out = [0.; 2];
        let mut n = 0;
        while n < self.live {
            let b = &mut self.bubbles[n];
            b.onset += b.rise * (1. - b.onset);
            let x = b.onset * b.level * w.sin(b.phase);
            b.phase = b.phase.wrapping_add(b.delta as u32);
            b.delta += b.climb;
            b.level *= b.loss;
            out[0] += x * b.gain[0];
            out[1] += x * b.gain[1];
            b.life -= 1;
            if b.life == 0 {
                self.live -= 1;
                self.bubbles.swap(n, self.live);
            } else {
                n += 1;
            }
        }
        self.hush += 0.00062 * (self.flow - self.hush);
        for (i, y) in out.iter_mut().enumerate() {
            self.stream[i] += self.high * (self.noise.signed() - self.stream[i]);
            self.rock[i] += self.low * (self.stream[i] - self.rock[i]);
            *y = self.hush * (*y + 0.0021 * (self.stream[i] - self.rock[i]));
        }
        out
    }
}
