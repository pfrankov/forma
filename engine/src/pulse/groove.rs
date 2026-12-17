//! The clock visits subdivisions slightly before their grid point.
//! The missing time is returned before each quarter note. No buffering,
//! negative sample delays or extra latency on the kick.
use super::{Mix, Pulse, Style};
use crate::{instruments::club::Timing, synth::Random};
pub(crate) fn advance(step: u8) -> f64 {
    if step.is_multiple_of(4) { 0. } else { 0.046875 }
}

impl Pulse {
    pub(super) fn timing(&self, step: u8, m: Mix, clock: u32) -> Timing {
        let tr = self.primary();
        let lead = advance(step) as f32 * 15. / m.bpm.max(38.);
        let phase = tr.age % 4;
        let shape = tr.moment.pressure;
        let lock = tr.program.rhythm % 3;
        // Signed offsets in milliseconds relative to the shared swung
        // grid. Keep the first click of the kick dead on the downbeat.
        let mut brush = Random::at(self.performance, clock, 41);
        let upper = self.upper();
        let shadow = if self.incoming_figure() {
            self.next.unwrap()
        } else {
            self.current
        };
        let push = if step % 4 == 3 { -1. } else { 1. };
        let drive = match tr.style {
            Style::Minimal => 0.64,
            Style::Dub => 0.93,
            Style::Deep => 1.,
            Style::House => 0.90,
        };
        let pulse = if phase == 3 { 0.75 } else { 1. };
        let snare = match tr.style {
            Style::Minimal => 0.6,
            Style::Dub => 1.1,
            Style::Deep => 1.6,
            Style::House => 0.9,
        };
        let hat = match lock {
            0 => -2.8,
            1 => 1.9,
            _ => push * 2.05,
        };
        let drum = if step > 8 { 3.4 } else { -2.2 };
        let bass = if tr.bass.trailing_zeros() == u32::from(step) {
            0.9 + f32::from(lock) * 0.71
        } else if step >= 13 {
            -2.7
        } else {
            1.4 * push
        };
        let chord = [-2.8, 0.4, 0.9][upper.registration()] + 1.2 * (0.65 - upper.moment.pressure);
        // Leave the answer a little behind the lead. The clock, not a
        // random choice on each key, gives the whole hand one gesture.
        let answer = match shadow.style {
            Style::Minimal => 0.5,
            Style::Dub => 1.1,
            Style::Deep => 1.5,
            Style::House => 0.6,
        } + 0.85 * push;
        let swing = self.swing * 15. / m.bpm.max(38.);
        let mut delay = [0.; 7];
        delay[0] = lead;
        for (row, x) in [0., snare, hat, drum, bass, chord, answer]
            .into_iter()
            .enumerate()
            .skip(1)
        {
            let scale = if step.is_multiple_of(4) && row != 1 {
                0.62
            } else {
                1.
            };
            let mut feel =
                (x * drive * pulse * scale + brush.signed() * 0.55 + 0.45 - shape) * 0.001;
            if step % 2 == 1 && feel > 0. {
                feel *= 1. - (swing * 22.).clamp(0., 0.55);
            }
            if self.accent.is_some_and(|a| a.at == step) && row >= 4 {
                feel = feel.min(0.0014);
            }
            delay[row] = (lead + feel).clamp(0., lead + 0.010);
        }
        if self.next.is_none()
            && let super::development::Bar::Pedal(score) = tr.parts[tr.age as usize % 4]
        {
            let gesture = 0.28 * score.placement(step);
            for (row, ms) in [
                (4, 0.36 * gesture),
                (5, gesture),
                (6, gesture + 0.65),
                (1, 0.35 * gesture + 0.6),
            ] {
                delay[row] = (lead + ms * 0.001).clamp(0., lead + 0.010);
            }
        }
        Timing { lead, delay }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pulse::Playlist;
    #[test]
    fn the_kick_owns_the_grid_while_the_ensemble_pushes_and_relaxes() {
        let mut ranges = [[0f32; 2]; 7];
        for tempo in [96., 126., 140.] {
            let plan = Playlist {
                bars: 48,
                blend: 16,
                count: 4,
                route: 228,
            };
            let mut p = Pulse::new(131971, 33, plan);
            let m = Mix {
                pulse: 1.,
                bpm: tempo,
                energy: 0.6,
                variety: 0.78,
                ..Default::default()
            };
            let mut quarters = 0f64;
            for _ in 0..240 {
                p.start_bar(m, plan);
                let mut now = 0f64;
                for step in 0..16 {
                    let x = p.step(step, m);
                    let t = x.timing;
                    if x.beats.kick.is_some() {
                        assert_eq!(t.delay[0], t.lead);
                        assert!(step.is_multiple_of(2));
                        if step.is_multiple_of(4) {
                            assert_eq!(t.lead, 0.);
                            assert!((now - quarters).abs() < 1e-6);
                        }
                    }
                    let shift = if step % 2 == 0 { 0. } else { p.swing as f64 };
                    assert!(
                        (now + f64::from(t.lead * tempo / 15.)
                            - quarters
                            - f64::from(step % 4)
                            - shift)
                            .abs()
                            < 0.00001
                    );
                    for (row, &v) in t.delay.iter().enumerate().skip(1) {
                        assert!((0.0..0.018).contains(&v));
                        ranges[row][0] = ranges[row][0].min(v - t.lead);
                        ranges[row][1] = ranges[row][1].max(v - t.lead);
                    }
                    now +=
                        1. + (if step % 2 == 0 {
                            p.swing as f64
                        } else {
                            -f64::from(p.swing)
                        }) + advance(step)
                            - advance(step + 1);
                    if step % 4 == 3 {
                        quarters += 4.;
                    }
                }
                assert!((now - 16.).abs() < 0.00001);
                quarters = 0.;
            }
        }
        assert!(ranges[2][0] < -0.001 && ranges[2][1] > 0.001);
        assert!(ranges[4][0] < -0.001 && ranges[4][1] > 0.001);
    }
}
