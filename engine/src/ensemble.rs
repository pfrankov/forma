//! Write the dependent voices after the lead has been performed into a Lane.
//! Styles choose the permitted accents, bass and articulation. The shared
//! solver owns time, pitch, clearance and the evidence for the inspector.
mod moving;
mod sustain;
#[cfg(test)]
mod tests;
use crate::{
    decision::Rule,
    harmony::{Chord, bit, distance},
    lane::{Head, Lane},
    rhythm::{Art, Value, fit},
    trace::{Header, Rank},
};
pub use moving::Counterpoint;
pub use sustain::{Desks, Presence};

#[derive(Clone, Copy, Default)]
pub struct Reply {
    // Source steps in the inspector start at one. Zero means no event.
    pub source: u8,
    pub pitch: i32,
    pub low_at: u8,
    pub low: i32,
    pub next: i32,
    pub target: u8,
}

impl Head {
    pub fn describe(self, h: &mut Header, seconds: f32) {
        if self.pitch == 0 {
            return;
        }
        h.line_at = (self.at + 1) as f32;
        h.line_pitch = self.pitch as f32;
        h.line_motion = self.motion as f32;
        h.line_prior = u8::from(self.carried) as f32;
        h.line_seconds = seconds.max(0.);
    }
}

impl Reply {
    pub fn describe(self, h: &mut Header) {
        h.reply_from = self.source as f32;
        h.reply_target = if self.source > 0 {
            (self.target + 1) as f32
        } else {
            0.
        };
        h.reply_key = self.pitch as f32;
        h.reply_low_at = self.low_at as f32;
        h.reply_low = self.low as f32;
        h.reply_next = self.next as f32;
    }
}

#[derive(Clone, Copy)]
pub struct Inside {
    pub link: Reply,
    pub rank: Rank,
    pub mark: Value,
    pub seconds: f32,
    price: i32,
}

/// The cost of using this accent and the foundation heard at that step.
/// A continuous pedal can have a pitch without a new attack in this bar.
pub struct Place {
    pub low: i32,
    pub low_at: u8,
    pub cost: i32,
    pub margin: f32,
}

#[derive(Default, Clone, Copy)]
pub struct Support {
    pub free: u16,
    pub blocked: u16,
    pub best: Option<Inside>,
}

impl<T: Copy> Lane<T> {
    /// Shape one breath with a small crest and a lighter release. This
    /// changes touch only. The written pitches, rubato and ties survive.
    pub fn inflection(&self, step: u8) -> f32 {
        let n = self.head(step);
        let before = self.heard(step);
        let (_, next) = self.next(step);
        let long = ((n.left - n.delay) / self.beat - 0.75).clamp(0., 1.75);
        let accent = if n.pitch == before.pitch {
            -0.12
        } else if n.motion > 0 && next != 0 && n.pitch > next {
            0.055
        } else if n.motion < 0 && (next == 0 || next > n.pitch) {
            -0.09
        } else {
            0.
        };
        1. + accent - 0.09 * long
    }

    // The highest finger is the ceiling. The bass actually played, which
    // may be an inversion or a pickup, supplies the other end of the chord.
    fn inside(
        &self,
        chord: Chord,
        link: Reply,
        prior: i32,
        width: u8,
        held: [i32; 3],
    ) -> Option<Rank> {
        let Reply {
            pitch, low, target, ..
        } = link;
        let floor = (pitch - 9).max(43).max(low + 7);
        let ceiling = (pitch - 3).min(68);
        let mut harmony = chord;
        harmony.mask = 0;
        for p in floor..=ceiling {
            if pitch - p != 6
                && chord.contains(p)
                && (low == 0 || !matches!(distance(p, low), 1 | 6))
            {
                harmony.mask |= bit(p);
            }
        }
        // The next syllable belongs to the melody, even when it lies
        // beyond the acoustic overlap of the two hands.
        if link.next != 0 {
            harmony.mask &= !bit(link.next);
        }
        let span = usize::from(width.div_ceil(2)) + 1;
        let mut room = self.occupied(target, span).across_octaves();
        for p in held.into_iter().filter(|p| *p > 0) {
            room.reserve(p);
            if p < 62 {
                room.add(p - 1);
                room.add(p + 1);
            }
        }
        let mut rank = Rank::search(Rule::Companion, floor..=ceiling, pitch - 4, prior).select(
            harmony,
            room,
            |p| {
                let travel = if prior == 0 { 0 } else { (p - prior).abs() };
                let third = matches!(pitch - p, 3 | 4);
                let root = low != 0 && distance(p, low) == 0;
                let core = [chord.bass, chord.guide, chord.support]
                    .into_iter()
                    .any(|q| distance(p, q) == 0);
                travel
                    + 4 * (travel - 5).max(0)
                    + if third { 0 } else { 5 }
                    + if core { 0 } else { 6 }
                    + if root { 3 } else { 0 }
            },
        );
        rank.original = pitch as f32;
        (rank.count > 0.).then_some(rank)
    }

    /// One inner note, wholly inside one upper gate. The response must
    /// clear both the current harmony and the next sung pitch class.
    pub fn accompany(
        &self,
        chord: Chord,
        prior: i32,
        held: [i32; 3],
        mut place: impl FnMut(Head, u8) -> Option<Place>,
    ) -> Support {
        let mut result = Support::default();
        let mut calls = self.attacks;
        while calls != 0 {
            let from = calls.trailing_zeros() as u8;
            calls &= calls - 1;
            let (end, next) = self.next(from);
            for at in from + 1..=(from + 3).min(14).min(end - 1) {
                let head = self.heard(at);
                if self.head(from).left - head.left <= head.delay {
                    continue;
                }
                let Some(spot) = place(head, at) else {
                    continue;
                };
                let left = head.left - spot.margin;
                if left < self.beat * 0.25 {
                    continue;
                }
                let width =
                    fit(12, (end - at) * 2).min(fit(12, (left * 8. / self.beat).round() as u8));
                let mark = Value::new(width, Art::Line);
                let seconds = mark.play(at, self.beat, self.swing, 0.95).seconds.min(left);
                if seconds < 0.11 {
                    continue;
                }
                result.free |= 1 << at;
                let link = Reply {
                    source: from + 1,
                    pitch: head.pitch,
                    target: at,
                    low_at: spot.low_at,
                    low: spot.low,
                    next,
                };
                let Some(rank) = self.inside(chord, link, prior, width, held) else {
                    result.blocked |= 1 << at;
                    continue;
                };
                let price = spot.cost + (12 - width) as i32 + (rank.price as i32).min(24) / 2;
                if result.best.is_none_or(|b| price < b.price) {
                    result.best = Some(Inside {
                        link,
                        rank,
                        mark,
                        seconds,
                        price,
                    });
                }
            }
        }
        result
    }
}
