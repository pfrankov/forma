//! A moving accompaniment has its own cell. Its register and response
//! depend on which part of the sung line it is crossing.
use crate::{
    harmony::{Spacing, distance, in_register},
    lane::{Head, Lane},
};

#[derive(Clone, Copy, Default)]
pub struct Counterpoint {
    pub lead: Head,
    pub space: Spacing,
    pub next: i32,
    pub steps: u8,
    held: [i32; 3],
}

impl<T: Copy> Lane<T> {
    pub fn counterpoint(&self, step: u8, held: [i32; 3]) -> Counterpoint {
        let lead = self.heard(step);
        let (end, next) = self.next(step);
        let steps = end - step;
        // Even a short figure can ring for a step past its finger gate.
        let mut space = self
            .occupied(step, usize::from(steps.min(4)) + 1)
            .across_octaves();
        for p in held {
            if p > 0 {
                space.add(p);
            }
        }
        if lead.left > 0. {
            for p in (52..=80).filter(|p| !matches!(distance(lead.pitch, *p), 3..=5)) {
                space.exclude(p);
            }
        }
        Counterpoint {
            lead,
            space,
            next,
            steps,
            held,
        }
    }
}
impl Counterpoint {
    /// Leave the foreground above the moving part. When the phrase
    /// releases, answer its last interval in the register of the cell.
    pub fn shape(&self, centre: i32, offset: i32) -> i32 {
        let n = self.lead;
        let aim = if n.left > 0. {
            n.pitch - 7 + offset / 3
        } else if n.pitch != 0 {
            let anchor = in_register(n.pitch, centre - 8);
            anchor + (offset * 2 + n.motion.clamp(-5, 5)) / 3
        } else {
            // A prelude belongs to the sounding chord. Nothing to echo yet.
            (self.held[2] + centre) / 2 + offset
        };
        if self.next != 0 && self.steps <= 4 {
            aim.min(self.next - 3)
        } else {
            aim
        }
    }
    pub fn price(&self, pitch: i32) -> i32 {
        let mut cost = 8 * i32::from(self.held.contains(&pitch));
        if self.next != 0 && self.steps <= 4 && distance(pitch, self.next) <= 1 {
            cost += 30;
        }
        cost
    }
}
