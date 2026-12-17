//! A short, played phrase shared by the rhythm section and both hands.
//! One chord can be the entire hook. A short pickup can extend into
//! the second bar. Keep the original positions so the trace can name them.
use super::Track;
#[derive(Clone, Copy, Default)]
pub(super) struct Motif {
    pub steps: u16,
    line: [u8; 3],
    count: usize,
}

impl Motif {
    pub fn hear(&mut self, bar: u8, step: u8, pitch: u8) {
        if self.count == self.line.len() || pitch == 0 {
            return;
        }
        self.steps |= 1 << step;
        self.line[self.count] = bar * 16 + step + 1;
        self.count += 1;
    }
    // A pedal record has just one pitched attack. The first two
    // offbeats in the original low line turn it into a drum phrase.
    pub fn hand_rhythm(self, tr: &Track) -> u16 {
        if !tr.mechanical() || self.steps == 0 {
            return self.steps;
        }
        let low = tr.cell_masks[0] & !0x1111;
        let head = low.isolate_lowest_one();
        let tail = (low ^ head).isolate_lowest_one();
        // Answer the first foot with the palm, and anticipate the
        // next one. Reuse that interval even when the bassist varies.
        let call = if tr.age.is_multiple_of(2) {
            head.rotate_left(1) | tail.rotate_right(1)
        } else {
            head.rotate_left(1) | tail.rotate_left(1)
        };
        (self.steps.rotate_left(3) | call) & !0x1111
    }

    // On a single sustained chord take the distance to its answering
    // bass pulse. Otherwise borrow the last interval in the rhythm.
    pub fn delay(self, tr: &Track) -> u8 {
        if self.count >= 2 {
            let last = self.line[self.count - 1];
            let prior = self.line[self.count - 2];
            let span = last - prior;
            return if span > 6 {
                span.div_ceil(2).clamp(3, 6)
            } else {
                span.max(2)
            };
        }
        let first = self.steps.trailing_zeros().min(15);
        let after = tr.cell_masks[0] & (0xffffu16.checked_shl(first + 3).unwrap_or(0));
        if after != 0 {
            (after.trailing_zeros() - first).min(6) as u8
        } else {
            [3, 6, 4, 3][(tr.program.rhythm % 4) as usize]
        }
    }
}
