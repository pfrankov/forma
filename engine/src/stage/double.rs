//! A second, gently drifting perspective for sustained sources. Only
//! the upper part of the spectrum crosses the room. The bottom octave
//! and the leading edge of a pluck stay close to the direct sound.
use crate::synth::{Frame, pole};

pub(super) struct Double {
    line: Box<[Frame]>,
    index: usize,
    mask: usize,
    length: Frame,
    excursion: Frame,
    phase: Frame,
    step: Frame,
    slow: Frame,
    highs: Frame,
    lo: f32,
    hi: f32,
}
impl Double {
    pub(super) fn new(rate: f32) -> Self {
        let len = ((rate * 0.027).ceil() as usize).next_power_of_two();
        Self {
            line: vec![[0.; 2]; len].into_boxed_slice(),
            index: 0,
            mask: len - 1,
            length: [0.0187 * rate, 0.0223 * rate],
            excursion: [0.00122 * rate, 0.00158 * rate],
            phase: [0.16, 0.71],
            step: [0.186 / rate, 0.223 / rate],
            slow: [0.; 2],
            highs: [0.; 2],
            lo: pole(231., rate),
            hi: pole(4140., rate),
        }
    }
    #[inline]
    pub fn process(&mut self, input: Frame) -> Frame {
        let mut y = [0.; 2];
        for (i, v) in input.into_iter().enumerate() {
            self.highs[i] += self.hi * (v - self.highs[i]);
            self.slow[i] += self.lo * (self.highs[i] - self.slow[i]);
            self.line[self.index][i] = self.highs[i] - self.slow[i];
            self.phase[i] += self.step[i];
            if self.phase[i] >= 1. {
                self.phase[i] -= 1.;
            }
            let p = self.phase[i] - 0.5;
            let delay = self.length[i] + 16. * p * (p.abs() - 0.5) * self.excursion[i];
            let k = delay as usize;
            let a = self.index.wrapping_sub(k) & self.mask;
            let b = a.wrapping_sub(1) & self.mask;
            let x = self.line[a][1 - i];
            y[i] = x + (self.line[b][1 - i] - x) * (delay - k as f32);
        }
        self.index = (self.index + 1) & self.mask;
        y
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_is_delayed_crossed_and_band_limited() {
        for rate in [44100., 48000., 96000.] {
            let mut unit = Double::new(rate);
            let mut onset = None;
            for i in 0..(rate * 0.16) as usize {
                let [l, r] = unit.process([1., 0.]);
                assert_eq!(l, 0.);
                if onset.is_none() && r.abs() > 0.01 {
                    onset = Some(i as f32 / rate);
                }
                if i as f32 > rate * 0.1 {
                    assert!(r.abs() < 0.0001);
                }
            }
            assert!((0.019..0.026).contains(&onset.unwrap()));
        }
    }
}
