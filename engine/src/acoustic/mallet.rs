//! A tuned wooden bar and its air column. The first three flexural modes
//! sit close to 1:4:10. The resonator is driven by the fundamental only.
//! The upper modes speak before the air has built up in the tube.
use super::{Mode, Touch};
use crate::synth::{Damper, Frame, Note, Random, Wave, decay};
use std::f32::consts::PI;

#[derive(Default)]
pub(super) struct Mallet {
    pub(super) damper: Damper,
    pub(super) left: u32,
    wait: u32,
    pan: Frame,
    bar: Mode,
    tube: Mode,
    casing: Mode,
    feed: f32,
    upper: [Mode; 9],
    radiate: [f32; 9],
    contact: u32,
    spread: f32,
    squeeze: f32,
    lift: f32,
}
impl Mallet {
    pub(super) fn excite(&mut self, n: &Note, w: &Wave, t: Touch, r: &mut Random) {
        let hz = n.hz(r);
        let hard = (0.5 * n.hardness(t) + 0.5 * n.velocity + 0.036 * r.signed()).clamp(0., 1.);
        // Impact nearer the centre preferentially excites symmetric modes.
        let point = 0.325 + 0.165 * r.unit();
        let register = (261.63 / hz).powf(0.38).clamp(0.67, 1.26);
        let life = n.fall * register * (1.07 + 1.07 * t.sustain) * (0.95 + 0.11 * r.unit());
        let coupling = 0.022 + 0.018 * register - 0.009 * hard;
        self.bar = Mode::new(hz, life, 0.96, w.rate);
        self.tube = Mode::new(hz * (0.997 + 0.004 * r.unit()), coupling, 0., w.rate);
        // Part of the bar's motion also reaches the case through the cord.
        // This small component is still present when the high modes die.
        self.casing = Mode::new(
            hz * (2.003 + 0.019 * r.signed()),
            life * 0.78,
            0.042 + 0.044 * hard,
            w.rate,
        );
        self.feed = 1.66 / (w.rate * coupling);
        self.spread = 0.051 + 0.084 * r.unit();
        self.damper = Damper::for_note(n, w.rate, 0.085);
        let hardness = 0.13 + 1.64 * hard.powi(2);
        let elastic = (0.48 + 0.61 * t.metal) * register;
        let bandwidth = 1260. + 3920. * hard.powi(2);
        // Relative frequency, 1/e time and unfiltered excitation. The
        // other, untuned bending and torsional modes die very quickly.
        let modes = [
            (3.996, 0.072, 0.66 * hardness),
            (10.078, 0.034, 1.03 * hardness * hardness),
            (2.713, 0.022, 0.14 * hardness),
            (5.387, 0.019, 0.19 * hardness),
            (6.877, 0.013, 0.18 * hardness),
            (9.137, 0.012, 0.17 * hardness),
            (13.595, 0.009, 0.21 * hardness),
            (16.811, 0.007, 0.24 * hardness),
            (18.792, 0.005, 0.19 * hardness),
        ];
        for (i, (ratio, tau, strength)) in modes.into_iter().enumerate() {
            let frequency = hz * ratio * (1. + if i < 2 { 0.0009 } else { 0.012 } * r.signed());
            let width = (1. + (frequency / bandwidth).powi(4)).sqrt().recip();
            let mode = (PI * point * (i + 2) as f32).sin();
            let load = (0.49 + 0.68 * mode.abs()) * (0.91 + 0.18 * r.unit());
            self.upper[i] = if frequency < 0.42 * w.rate {
                Mode::new(frequency, tau * elastic, strength * load * width, w.rate)
            } else {
                Mode::default()
            };
            self.radiate[i] = 0.31 * r.signed();
        }
        self.pan = n.stereo();
        self.left = (life * 7.1 * w.rate) as u32;
        self.wait = (n.delay * w.rate) as u32;
        self.contact = (0.56 * elastic * w.rate) as u32;
        self.squeeze = 1.;
        self.lift = decay(
            0.00078 + 0.0041 * (1. - hard).powi(2) + 0.18 * n.rise,
            w.rate,
        );
    }
    #[inline]
    pub(super) fn sample(&mut self, out: &mut Frame) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        let air = self.tube.step(self.feed * self.bar.x);
        let front = self.bar.step(0.);
        let mut tone = air + 0.28 * front + self.casing.step(0.);
        let mut side = (front - air) * self.spread;
        if self.contact > 0 {
            let mut head = 0.;
            let mut image = 0.;
            for (mode, angle) in self.upper.iter_mut().zip(self.radiate) {
                let sample = mode.step(0.);
                head += sample;
                image += angle * sample;
            }
            let end = (self.contact as f32 / 384.).min(1.);
            tone += head * end;
            side += image * end;
            self.contact -= 1;
        }
        let env = self.damper.tick() * (1. - self.squeeze) * (self.left as f32 / 512.).min(1.);
        out[0] += (tone + side) * env * self.pan[0];
        out[1] += (tone - side) * env * self.pan[1];
        self.squeeze *= self.lift;
        self.left -= 1;
        if self.damper.done() {
            self.left = 0;
        }
    }
}
