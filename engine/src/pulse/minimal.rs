//! Four ways to develop a minimal record from its written subject.
//! A record chooses once. Parts make room for the same accent.
use super::{Method, Style, Track};
use crate::movement::Role;

impl Track {
    // A single voice gets its own seat away from the kick and bass.
    // Keep this side through recalls, even when the answer is delayed.
    pub(super) fn solo_pan(&self) -> f32 {
        0.31 * self.sway.signum() + 0.32 * self.sway
    }

    // One physical gesture spans the cell. The moving accent and
    // cutoff share the same phrase rather than retriggering one envelope
    // at the same brightness and force on every step.
    pub(super) fn inflect(&self, step: u8) -> (f32, f32) {
        let first = self.written.trailing_zeros().min(15) as u8;
        let last = 15u8.saturating_sub(self.written.leading_zeros() as u8);
        let at =
            f32::from(step.saturating_sub(first)) / f32::from(last.saturating_sub(first).max(1));
        let pressure = self.moment.pressure;
        let voice = match self.subject.method {
            Method::Arch => {
                let up = (self.age % 4 < 2) ^ (self.moment.role == Role::Response);
                if up {
                    1.45 * at - 0.55
                } else {
                    0.67 - 1.24 * at
                }
            }
            Method::Period => {
                if first >= 8 {
                    0.65
                } else {
                    0.26 - 1.04 * at
                }
            }
            Method::Riff => {
                let index = self.age.wrapping_mul(16) + u32::from(step);
                [1., -0.31, 0.14, -0.61][(index / 3 % 4) as usize]
            }
            Method::Pedal => 0.91 - 1.5 * pressure,
        };
        (1. + 0.14 * voice, 0.29 * voice + 0.21 * (pressure - 0.46))
    }

    pub(super) fn minimal_parts(&mut self) {
        use Method::*;
        let m = self.moment;
        if self.style != Style::Minimal
            || matches!(
                m.role,
                Role::Space | Role::Suspend | Role::Mix | Role::Close
            )
        {
            return;
        }
        let at = m.at;
        let lift = matches!(m.role, Role::Crest | Role::Rise);
        let tail = at % 8 == 7;
        match self.subject.method {
            // Let the first entrance speak. Thereafter a three-step
            // accent travels through the four-beat metre, settling at
            // the cadence. The bass states the metre underneath it.
            Riff if at >= 2 && !tail && self.keys != 0 => {
                let offset = (self.program.motif as u32 + 2) % 3;
                let phase = (offset + 3 - (at as u32 % 3)) % 3;
                let rotation = 0x9249u16.wrapping_shl(phase);
                let upper = rotation
                    & if lift {
                        0x7fff
                    } else if at % 2 == 1 {
                        0x0ff0
                    } else {
                        0x1fff
                    };
                self.keys = upper;
                self.bass = [0x0404, 0x0084, 0x0802, 0x0204][(self.program.rhythm / 4) as usize];
            }
            // A drum-led record. The pitched part leaves complete bars
            // unoccupied. There is no answering chord in these holes.
            Pedal => {
                self.keys = if at.is_multiple_of(4) || lift && at % 4 == 2 {
                    self.keys.isolate_lowest_one()
                } else {
                    0
                };
                if !tail && at > 0 {
                    let foot = [0x0842, 0x2044, 0x1084, 0x0812][(self.program.rhythm / 4) as usize];
                    self.bass = if at % 4 == 3 { foot & 0x00ff } else { foot };
                }
            }
            // A low question and a high answer. Swap the space occupied
            // by each hand once per pair. Keep the beat in the kick.
            Period if !tail && self.keys != 0 => {
                let flip = (self.program.motif & 1) ^ (at & 1);
                let early = if self.program.rhythm & 1 == 0 {
                    0x0042
                } else {
                    0x0084
                };
                let late = if lift { 0x4800 } else { 0x0800 };
                (self.keys, self.bass) = if flip == 0 {
                    (late, early)
                } else {
                    (early, late)
                };
            }
            // The long curve keeps the writer's legato phrase.
            _ => {}
        }
    }
    pub(super) fn mechanical(self) -> bool {
        self.style == Style::Minimal && self.subject.method == Method::Pedal
    }
}
