//! A small room around the kit. High-pass the send, not the main kick.
//! Four unequal paths exchange energy through an orthogonal reflection.
//! All delays and per-path decay rates are set at stream construction.
use super::{Frame, Line, pole};

pub(super) struct DrumRoom {
    low: Frame,
    lower: Frame,
    cutoff: f32,
    absorption: f32,
    lines: [Line; 4],
    reflectivity: [f32; 4],
}

impl DrumRoom {
    pub fn new(rate: f32) -> Self {
        let delay = [0.0113, 0.0167, 0.0193, 0.0271];
        Self {
            low: [0.; 2],
            lower: [0.; 2],
            cutoff: pole(256., rate),
            absorption: pole(8910., rate),
            lines: delay.map(|t| Line::new(rate, t)),
            reflectivity: delay.map(|t| 0.001f32.powf(t / 0.314)),
        }
    }

    #[inline]
    pub fn process(&mut self, mut input: Frame) -> Frame {
        for (j, x) in input.iter_mut().enumerate() {
            self.low[j] += self.cutoff * (*x - self.low[j]);
            *x -= self.low[j];
            self.lower[j] += self.cutoff * (*x - self.lower[j]);
            *x -= self.lower[j];
        }
        let [l, r] = input;
        let outputs = self.lines.each_mut().map(|line| {
            let sample = line.buffer[line.cursor];
            line.state += self.absorption * (sample - line.state);
            line.state
        });
        let [a, b, c, d] = outputs;
        let twice_mean = 0.5 * (a + b + c + d);
        let feed = [l, r, -r, -l];
        for (i, line) in self.lines.iter_mut().enumerate() {
            line.write(0.64 * feed[i] + (twice_mean - outputs[i]) * self.reflectivity[i]);
        }
        // The lateral pair cancels on a mono fold-down. The first
        // reflections (a, b) are still audible in the centre.
        let side = 0.79 * (d - c);
        [a + side, b - side]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reflections_follow_the_attack_and_leave_the_kick_centre_clear() {
        for rate in [44100., 48000., 96000.] {
            let mut room = DrumRoom::new(rate);
            let mut energy = [0.; 2];
            let mut side = 0.;
            let mut tail = 0.;
            let mut bass = DrumRoom::new(rate);
            let mut leak = 0.;
            for i in 0..rate as usize {
                let t = i as f32 / rate;
                let hit = if i == 0 { 1. } else { 0. };
                let pair = room.process([hit; 2]);
                if t < 0.011 {
                    assert_eq!(pair, [0., 0.]);
                }
                for j in 0..2 {
                    let e = pair[j] * pair[j];
                    energy[j] += e;
                    if t > 0.35 {
                        tail += e
                    }
                }
                side += (pair[0] - pair[1]).powi(2);
                let low = bass.process([(t * 50. * std::f32::consts::TAU).sin(); 2]);
                if t > 0.2 {
                    leak += low[0] * low[0] + low[1] * low[1]
                }
            }
            assert!(energy.iter().all(|&v| v > 0.06 && v < 1.1));
            assert!(side > 0.1 && tail < 1e-6 && leak / rate < 0.004);
        }
    }
}
