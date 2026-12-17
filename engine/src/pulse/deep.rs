//! The turn into a rest and the four bars through it. Keep the first
//! and last steps of the bassist's own two-feel. Let the subject decide
//! which of those steps to give up and where the drummer counts back in.
use super::{Method, Style, Track, sequence::Sequence};
use crate::movement::Role;

#[derive(Clone, Copy, Debug)]
pub(super) struct Turn {
    pub bass: u16,
    kick: u16,
    hat: u16,
    back: u16,
}

impl Turn {
    pub fn drums(self, line: &mut Sequence) {
        line.kick = self.kick;
        line.clap = self.back;
        // Keep a closed foot on a pair of offbeats while the bass
        // stretches. A single bright splash in an empty bar reads as a cue.
        let count = if self.kick.count_ones() <= 2 {
            0x0404
        } else {
            0x0040
        };
        line.hats = (self.hat | count) & !(line.harmony | line.figure);
        line.wanted = 0;
        line.shaker = 0;
    }
}

impl Track {
    pub(super) fn deep_turn(&self) -> Option<Turn> {
        use Method::*;
        use Role::*;
        let m = self.moment;
        if self.development.extended() || self.style != Style::Deep || m.at < 8 {
            return None;
        }
        // Guard the reprise and all bar-one entrances. A long suspension
        // gets a single four-bar gesture before resuming its normal groove.
        let index = match m.role {
            Space | Suspend if m.offset < 4 => m.offset as usize,
            Response | Close | Suspend if self.age % 8 == 7 => 3,
            _ => return None,
        };
        let head = (self.cell_masks[0] & 0xff).isolate_lowest_one();
        let tail = (self.cell_masks[0] & 0x0f00).isolate_lowest_one();
        debug_assert!(head != 0 && tail != 0);
        let pair = head | tail;
        let (bass, kick, hat, back) = match self.subject.method {
            // The riff passes its offbeat to the bass. A short kick
            // follows, then steps back under the final pickup.
            Riff => [
                (pair, 0x0101, 0x0040, 0),
                (head | 0x2000, 0x1001, 0x0400, 0),
                (pair, 0x0101, 0x4040, 0x1000),
                (pair | 0x4000, 0x0111, 0x0040, 0),
            ],
            // The arch opens out to a single long root, with room after
            // the high note. Restore the count from the end of the bar.
            Arch => [
                (pair, 0x0001, 0, 0),
                (0x0001, 0x0100, 0x4000, 0),
                (tail, 0x1001, 0x0040, 0),
                (head | 0x2000, 0x1101, 0x0400, 0),
            ],
            // Keep one bass attack in exactly the same place while the
            // drummer stretches the space above the pedal.
            Pedal => [
                (head | 0x0400, 0x1111, 0, 0),
                (head, 0x0101, 0x4040, 0),
                (head, 0x0101, 0x0040, 0),
                (pair, 0x1111, 0x4040, 0x1000),
            ],
            // Two related pairs. An isolated backbeat belongs to the
            // answer, not to the question.
            Period => [
                (pair, 0x1001, 0x0400, 0),
                (tail, 0x0101, 0, 0x0010),
                (pair, 0x1001, 0x0400, 0),
                (tail | 0x4000, 0x0101, 0x0040, 0x0010),
            ],
        }[index];
        Some(Turn {
            bass,
            kick,
            hat,
            back,
        })
    }
}
