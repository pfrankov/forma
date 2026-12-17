//! A pitched figure has no audio state. A score gives it playable windows
//! and a harmony; changing the performer never consumes its random stream.
use crate::{ensemble::Counterpoint, harmony::Chord, instruments::Strike, synth::Random};

#[derive(Debug, Clone, Copy)]
pub enum Gesture {
    Call,
    Answer,
    Rise,
    Farewell,
}
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub shape: Gesture,
    pub shift: u32,
    pub weight: f32,
    pub reverse: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Figure {
    pulse: u16,
    targets: [i32; 6],
    accent: [f32; 6],
    touch: [f32; 6],
    center: i32,
    spread: f32,
    last: i32,
    prior: i32,
    pub decision: crate::trace::Rank,
}

fn mask(steps: &[u8]) -> u16 {
    steps.iter().fold(0, |bits, i| bits | (1 << i))
}

impl Figure {
    pub fn compose(r: &mut Random, center: i32) -> Self {
        // The same rhythm and contour are revisited in altered form.
        let pulse = mask(
            r.choose(&[
                [0, 3, 6, 8, 12, 14],
                [0, 2, 5, 8, 10, 14],
                [0, 4, 6, 9, 12, 14],
                [0, 3, 5, 7, 10, 13],
                [0, 2, 4, 7, 11, 14],
            ])
            .as_slice(),
        );
        let targets = r.choose(&[
            [-5, 0, 4, 7, 4, 0],
            [-3, 4, 0, 7, 9, 4],
            [-6, -2, 5, 1, 7, 0],
            [2, 5, 0, 4, -3, -6],
            [0, 4, -3, 2, 7, 4],
            [4, 0, -5, 2, 5, 0],
        ]);
        Self {
            pulse,
            targets,
            center: center.clamp(57, 72),
            spread: 0.24 + 0.18 * r.unit(),
            accent: [1., 0.56, 0.78, 0.91, 0.66, 0.54].map(|x| x * (0.93 + 0.11 * r.unit())),
            touch: [0.91, 0.83, 0.90, 0.82, 0.80, 0.95].map(|x| x * (0.86 + 0.17 * r.unit())),
            last: center,
            prior: 0,
            decision: Default::default(),
        }
    }
    fn note(&mut self, c: Chord, goal: i32, part: Counterpoint) -> Option<i32> {
        // Minimise contour error and movement together. Repeating the
        // same note or immediately reversing a leap has an audible cost.
        // The target still belongs to the register of the phrase, but
        // the reachable window follows the previous *played* pitch.
        let lo = (self.last - 9).max(52);
        let hi = (self.last + 9).min(if part.lead.left > 0. {
            part.lead.pitch - 3
        } else {
            80
        });
        let mut available = part.space;
        // An existing common tone may link two different syllables, but
        // a sustained melody never needs the same reply on both sides of
        // the bar line. Rest if that is the only legal choice.
        if self.last == self.prior || (part.lead.left > 0. && part.lead.carried) {
            available.exclude(self.last);
        }
        self.decision =
            crate::trace::Rank::search(crate::decision::Rule::Figure, lo..=hi, goal, self.last)
                .select(c, available, |n| {
                    let step = (n - self.last).abs();
                    (n - goal).abs() * 5
                        + step
                        + part.price(n)
                        + (step - 7).max(0) * 16
                        + 25 * i32::from(n == self.last)
                        + 5 * i32::from(n == self.prior)
                });
        self.decision.prior = self.prior as f32;
        if self.decision.count == 0. {
            return None;
        }
        let note = self.decision.note();
        self.prior = self.last;
        self.last = note;
        Some(note)
    }
    pub fn rhythm(&self, window: Window) -> u16 {
        use Gesture::*;
        let cell = match window.shape {
            Call => self.pulse & 0x1fff,
            Answer => self.pulse & 0x0fff,
            Rise => self.pulse,
            Farewell => self.pulse & 0x007f,
        };
        cell.rotate_left(window.shift)
    }
    pub fn play(
        &mut self,
        step: u8,
        c: Chord,
        beat: f32,
        window: Window,
        part: Counterpoint,
    ) -> Option<Strike> {
        use Gesture::*;
        let rhythm = self.rhythm(window);
        let i = 1u16 << step;
        if rhythm & i == 0 {
            return None;
        }
        let k = (rhythm & (i - 1)).count_ones() as usize;
        let end = (rhythm >> step) == 1;
        let offset = match window.shape {
            Call => self.targets[k],
            Answer => self.targets[k] + if k == 0 { 0 } else { -3 },
            Rise => self.targets[k] + [0, 0, 2, 2, 4, 4][k],
            Farewell => self.targets[k] / 2 - (k as i32) * 2,
        };
        let offset = if window.reverse { -offset } else { offset };
        let goal = part.shape(self.center, offset).clamp(52, 80);
        let pitch = self.note(c, goal, part)?;
        self.decision.original = (self.center + offset) as f32;
        self.decision.landing = part.next as f32;
        let velocity = self.accent[k] * window.weight;
        let arc = (1. - (k as f32 * 0.40 - 1.).powi(2)).max(0.);
        let pan = self.spread * (k as f32 * 1.14 - 1.4).sin();
        use crate::rhythm::{Art, Value};
        let units = match (window.shape, end) {
            (Farewell, _) | (_, true) => 6,
            (Rise, false) => [2, 2, 4, 2, 3, 4][k],
            (Answer, false) => [4, 2, 3, 4, 2, 3][k],
            _ => [4, 2, 4, 3, 2, 4][k],
        };
        // Only the current harmony and solo are known. Leave space for
        // the next bar, including when a rotated cell ends on step 16.
        let units = crate::rhythm::fit(units, part.steps * 2);
        let mark = Value::new(
            units,
            if end {
                Art::Landing
            } else if units <= 2 {
                Art::Short
            } else {
                Art::Line
            },
        );
        Some(Strike {
            mark,
            pitch,
            velocity,
            seconds: mark.play(step, beat, 0., self.touch[k]).seconds,
            level: (0.016 + 0.017 * velocity) * window.weight,
            colour: (0.22 + velocity * 0.43 + 0.24 * arc).clamp(0., 1.),
            pan: if window.reverse { -pan } else { pan },
        })
    }
}

#[test]
fn a_crowded_register_leaves_a_rest_with_no_change_of_anchor() {
    let mut figure = Figure::compose(&mut Random::new(547), 62);
    let c = Chord::new(36, 3, true);
    let mut blocked = Counterpoint::default();
    for note in 52..=80 {
        blocked.space.reserve(note)
    }
    let pair = (figure.last, figure.prior);
    assert!(figure.note(c, 66, blocked).is_none());
    assert_eq!((figure.last, figure.prior), pair);
    let next = figure.note(c, 80, Default::default()).unwrap();
    assert!(c.contains(next) && (next - pair.0).abs() <= 9);
}
