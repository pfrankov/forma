//! Keep the engine's winning cost and the next two legal choices in one
//! stable pass. Equal scores retain the original enumeration order.
use crate::{
    harmony::{Chord, Spacing},
    trace::{Rank, Voicing},
};

#[repr(u8)]
#[derive(Clone, Copy, Debug)]
pub enum Rule {
    Figure = 1,
    Cell = 3,
    Answer,
    Neighbour,
    Theme,
    Phrase,
    Cadence,
    Recall,
    Passing,
    Contour,
    Reflection,
    Entry,
    Motion,
    Companion,
    Thread,
    Develop,
    Landmark,
    Ostinato,
    Augment,
}
impl Rank {
    pub fn search(
        rule: Rule,
        range: std::ops::RangeInclusive<i32>,
        goal: i32,
        previous: i32,
    ) -> Self {
        Self {
            kind: rule as u8 as f32,
            goal: goal as f32,
            previous: previous as f32,
            low: *range.start() as f32,
            high: *range.end() as f32,
            ..Self::default()
        }
    }
    pub fn select(mut self, c: Chord, space: Spacing, price: impl Fn(i32) -> i32) -> Self {
        for n in self.low as i32..=self.high as i32 {
            if !c.contains(n) {
                continue;
            }
            let cost = price(n) as f32;
            if !space.clear(n) {
                if self.blocks == 0. || cost < self.block_cost {
                    self.excluded = n as f32;
                    self.block_cost = cost;
                }
                self.blocks += 1.;
                continue;
            }
            let (mut pitch, mut cost) = (n as f32, cost);
            for (kept, weight) in [
                (&mut self.pitch, &mut self.price),
                (&mut self.other, &mut self.cost),
                (&mut self.third, &mut self.cost3),
            ] {
                if *kept == 0. || cost < *weight {
                    std::mem::swap(kept, &mut pitch);
                    std::mem::swap(weight, &mut cost);
                }
            }
            self.count += 1.;
        }
        self
    }
    pub fn note(self) -> i32 {
        debug_assert!(self.count > 0.);
        self.pitch as i32
    }
    pub fn on(mut self, row: u8) -> Self {
        self.row = row as f32;
        self
    }
}
impl Voicing {
    pub fn from_previous([lo, mid, hi]: [i32; 3]) -> Self {
        Self {
            prev_low: lo as f32,
            prev_mid: mid as f32,
            prev_high: hi as f32,
            ..Default::default()
        }
    }
    pub fn offer(&mut self, notes: [i32; 3], cost: i32) -> bool {
        let [lo, mid, hi] = notes.map(|p| p as f32);
        let cost = cost as f32;
        let wins = self.count == 0. || cost < self.cost;
        if wins {
            (self.low2, self.mid2, self.high2, self.cost2) =
                (self.low, self.mid, self.high, self.cost);
            (self.low, self.mid, self.high, self.cost) = (lo, mid, hi, cost);
        } else if self.count == 1. || cost < self.cost2 {
            (self.low2, self.mid2, self.high2, self.cost2) = (lo, mid, hi, cost);
        }
        self.count += 1.;
        wins
    }
}
