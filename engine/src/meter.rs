//! Read-only taps. The renderer never waits for the display. Finish a
//! frame only when the browser asks, with no memory growth or FFT.
use crate::stage::{Part, Tracks};
use crate::synth::Frame;

#[derive(Default)]
pub struct Meter {
    pub enabled: bool,
    count: u32,
    impulse: f32,
    low: f32,
    voice: f32,
    air: f32,
    side: f32,
    pluck: f32,
    values: [f32; 6],
}
impl Meter {
    #[inline]
    pub fn push(&mut self, parts: &Tracks, kick: f32, contact: Frame) {
        let [left, right] = parts[Part::Bass as usize];
        self.count += 1;
        self.impulse = self.impulse.max(kick);
        self.low += left * left + right * right;
        let [p, q] = parts[Part::Pluck as usize];
        self.pluck += p * p + q * q;
        let mut high = [0.; 2];
        for [a, b] in &parts[Part::Pluck as usize..] {
            high[0] += a;
            high[1] += b;
        }
        let a = high[0] * high[0];
        let b = high[1] * high[1];
        self.voice += a + b;
        self.side += b - a;
        self.air += contact[0] * contact[0] + contact[1] * contact[1];
    }
    pub fn finish(&mut self) -> *const f32 {
        let scale = 0.5 / self.count.max(1) as f32;
        let values = [
            self.impulse,
            (self.low * scale).sqrt(),
            (self.voice * scale).sqrt(),
            (self.air * scale).sqrt(),
            self.side / (self.voice + 0.000001),
            (self.pluck * scale).sqrt(),
        ];
        *self = Self {
            enabled: self.enabled,
            values,
            ..Self::default()
        };
        self.values.as_ptr()
    }
}
