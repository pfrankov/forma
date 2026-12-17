//! A felt hammer driving a vibrating tine and a nonlinear magnetic pickup.
use super::{Mode, Touch};
use crate::synth::{Damper, Frame, Note, Random, Wave, decay, pole};

#[derive(Default)]
pub(crate) struct Hammer {
    pub(super) damper: Damper,
    modes: [Mode; 8],
    wait: u32,
    pub(super) left: u32,
    pub(super) midi: i32,
    pan: Frame,
    attack: f32,
    rise: f32,
    spread: f32,
    key: Mode,
    stop: Mode,
    release: u32,
    gap: f32,
    offset: f32,
    decay: f32,
    previous: Frame,
    corner: f32,
    low: Frame,
}
impl Hammer {
    pub(crate) fn excite(&mut self, n: &Note, w: &Wave, t: Touch, r: &mut Random) {
        let hz = n.hz(r);
        let note = (n.midi - 48) as f32 / 36.;
        let key = (1. - 0.25 * note).clamp(0.68, 1.08);
        let hard =
            (0.16 * n.velocity + 1.06 * n.hardness(t) - 0.12 + 0.066 * r.signed()).clamp(0., 1.);
        let life = n.fall * (0.69 + 0.81 * t.sustain) * key * (0.93 + 0.12 * r.unit());
        self.pan = n.stereo();
        self.damper = Damper::for_note(n, w.rate, 0.067 + 0.04 * t.sustain);
        self.midi = n.midi;
        self.wait = (n.delay * w.rate) as u32;
        self.left = (life * 7.3 * w.rate) as u32;
        self.rise = decay(
            0.00087 + 0.0041 * (1. - hard).powi(2) + n.rise * 0.083,
            w.rate,
        );
        self.attack = 1.;
        self.spread = 0.41 + 0.32 * r.unit();
        self.key = Mode::new(
            104. + 73. * r.unit(),
            0.017 + 0.011 * r.unit(),
            0.11 + 0.16 * hard,
            w.rate,
        );
        self.stop = Mode::new(125. + 51. * r.unit(), 0.024, 0.034 + 0.025 * hard, w.rate);
        let natural = (w.rate * life * (1.18 + 0.89 * r.unit())) as u32;
        self.release = n
            .gate
            .map_or(natural, |g| (w.rate * g.seconds).round() as u32);
        // Two polarizations, a tone bar and a few rapidly damped bending
        // modes. The higher modes only excite the attack of the pickup.
        let split = 0.0014 + 0.0011 * r.unit();
        let h = 0.18 + 1.06 * hard;
        for (i, (ratio, tau, gain)) in [
            (1., 0.82, 0.87),
            (1. + split, 1.28, 0.31),
            (0.9975, 1.63, 0.13),
            (2.0008, 1.07, 0.69 * h),
            (3.003, 0.72, 0.29 * h),
            (5.984, 0.079, 0.114 * h * h),
            (15.87, 0.020, 0.027 * h * h),
            (3.995, 0.23, 0.14 * h),
        ]
        .into_iter()
        .enumerate()
        {
            let freq = hz * ratio;
            self.modes[i] = if freq < 0.41 * w.rate {
                Mode::new(freq, life * tau, gain, w.rate)
            } else {
                Mode::default()
            };
        }
        self.gap = 0.64 + hard * 1.47;
        self.offset = 0.31 + 0.36 * r.unit();
        self.decay = decay(life * 1.07, w.rate);
        self.previous = [0.; 2];
        self.low = [0.; 2];
        self.corner = pole(910. + 1890. * hard + 0.97 * hz, w.rate);
    }

    #[inline]
    fn pickup(&mut self) -> Frame {
        let mut v = [0.; 8];
        for (i, x) in v.iter_mut().enumerate() {
            *x = self.modes[i].step(0.);
        }
        let main = v[0] + v[1] + v[2];
        let flex = v[3] + v[4] + v[5] + v[6] + v[7];
        let sw = self.spread * (0.37 * v[1] - 0.33 * v[2] + 0.44 * v[3]);
        // The slope of the magnetic flux curve is different on the two
        // half-cycles. As displacement falls, the pickup becomes more linear.
        let gap = self.gap;
        self.gap *= self.decay;
        let mut out = [0.; 2];
        for (j, side) in [-sw, sw].into_iter().enumerate() {
            let x = main + flex + side;
            let z = x * (0.64 + 0.42 * gap) + self.offset;
            let pickup = 1.84
                * (z / (1. + 0.51 * z * z).sqrt()
                    - self.offset / (1. + 0.51 * self.offset * self.offset).sqrt());
            self.previous[j] += self.corner * (pickup - self.previous[j]);
            self.low[j] += self.corner * (self.previous[j] - self.low[j]);
            out[j] = 0.57 * self.low[j];
        }
        out
    }

    #[inline]
    pub(crate) fn sample(&mut self, out: &mut Frame) {
        if self.left == 0 {
            return;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        let mut sound = self.pickup();
        let felt = self.key.step(0.);
        let release = if self.release == 0 {
            self.stop.step(0.)
        } else {
            self.release -= 1;
            0.
        };
        let vol = self.damper.tick() * (1. - self.attack) * (self.left as f32 / 1024.).min(1.);
        for (j, y) in sound.iter_mut().enumerate() {
            *y += felt + release;
            out[j] += *y * vol * self.pan[j];
        }
        self.attack *= self.rise;
        self.left -= 1;
        if self.damper.done() {
            self.left = 0;
        }
    }
}
