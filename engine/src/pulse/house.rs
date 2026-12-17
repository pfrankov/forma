//! The backbeat, bass and keyboard share a two-bar idea. Keep it across
//! changes of harmony, registration and section. During a blend the
//! common sequencer owns the drums, even between two house records.
use super::{Track, sequence::Sequence, track::pattern};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Feel {
    Octaves,
    Skip,
    Hold,
    Tresillo,
}

// What survives a drop in density? Keep one answer for this record.
// These are reductions of the line, not another drum lane or loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Break {
    Downbeat,
    Rim,
    Offbeat,
    HalfTime,
}

impl Break {
    pub(super) fn write(self, tr: Track, line: &mut Sequence) {
        use Break::*;
        let bar = (tr.age % 4) as usize;
        let (kick, back, hat) = match self {
            // The bass carries the first missing beat. Only the count
            // on one remains before the four quarters come back.
            Downbeat => [
                (0x0001, 0, 0x0040),
                (0x0101, 0x1000, 0),
                (0x1101, 0, 0x0400),
                (0x1111, 0x1000, 0x4040),
            ],
            // Keep the two and leave the four open for the reply.
            Rim => [
                (0x1101, 0x0010, 0),
                (0x0100, 0x0010, 0x4000),
                (0x0101, 0, 0x0040),
                (0x1101, 0x0010, 0x0400),
            ],
            // No clap. A pair of offbeats holds the space while the
            // answer moves past the centre of the third bar.
            Offbeat => [
                (0x1111, 0, 0x0404),
                (0x1001, 0, 0x4040),
                (0x0001, 0, 0x0404),
                (0x1101, 0x1000, 0x0040),
            ],
            // Widen the distance between kicks. The backbeat speaks
            // only once a bar, and breathes on the harmonic answer.
            HalfTime => [
                (0x0101, 0x1000, 0),
                (0x0041, 0x1000, 0x0004),
                (0x0101, 0, 0x4000),
                (0x1101, 0x1000, 0x0404),
            ],
        }[bar];
        line.kick = kick;
        line.clap = back;
        line.hats = hat & !(line.harmony | line.figure);
        // In a half-time break the pedal comes up only on the way
        // back. A break carried by offbeats opens right from its call.
        line.wanted = match self {
            Downbeat | HalfTime if bar < 3 => 0,
            Rim => hat & 0x4040,
            _ => hat,
        };
        line.shaker = 0;
    }

    pub fn arrival(self, tr: &Track, at: u8) -> u8 {
        // Resolve the same pitch, on a weak division shaped by the
        // two-bar motion. Retain room for at least one held quarter.
        let start = match self {
            Self::Downbeat => at,
            Self::Rim => 2,
            Self::Offbeat => 9,
            Self::HalfTime => 6,
        };
        let mut answer = start;
        let mut distance = u8::MAX;
        for s in 0..=11_u8 {
            if tr.bass & (1 << s) == 0 && s.abs_diff(start) <= distance {
                answer = s;
                distance = s.abs_diff(start);
            }
        }
        answer
    }
}

impl Track {
    pub(super) fn breakdown(&self) -> Option<Break> {
        if self.style != super::Style::House || self.age < 8 {
            return None;
        }
        if !self.reduced() {
            return None;
        }
        let p = self.program;
        let shape = (p.rhythm + 2 * (p.motif % 2) + self.drum as u8) % 4;
        Some([Break::Downbeat, Break::Rim, Break::Offbeat, Break::HalfTime][shape as usize])
    }
    pub(super) fn house_feel(&self) -> Feel {
        Feel::of(self.program.rhythm)
    }
}

impl Feel {
    pub(super) fn of(rhythm: u8) -> Self {
        [Self::Octaves, Self::Skip, Self::Hold, Self::Tresillo][(rhythm / 4) as usize]
    }

    // Bassist is cast once. The different lengths suit different attacks.
    pub(super) fn low(self, motif: u8) -> usize {
        (match self {
            Self::Octaves => [0, 1, 0, 3],
            Self::Skip => [1, 2, 0, 1],
            Self::Hold => [2, 3, 0, 2],
            Self::Tresillo => [3, 0, 3, 1],
        })[(motif % 4) as usize]
    }

    pub(super) fn swing(self) -> f32 {
        match self {
            Self::Octaves => 0.042,
            Self::Skip => 0.176,
            Self::Hold => 0.096,
            Self::Tresillo => 0.065,
        }
    }

    // Each pair has room for the other hand. The variant moves a pickup
    // or a chord without changing the accents that identify the line.
    pub(super) fn call(self, variant: usize) -> (&'static [u8], &'static [u8]) {
        match self {
            Self::Octaves => [
                (&[2, 6, 9, 14][..], &[1, 5, 11][..]),
                (&[2, 5, 10, 14], &[3, 7, 12]),
                (&[2, 6, 11, 14], &[0, 5, 10]),
                (&[2, 6, 10, 15], &[1, 7, 13]),
            ][variant],
            Self::Skip => [
                (&[2, 7, 13][..], &[3, 9][..]),
                (&[3, 6, 11], &[1, 10, 15]),
                (&[2, 9, 13], &[3, 7]),
                (&[1, 7, 11], &[2, 9, 14]),
            ][variant],
            Self::Hold => [
                (&[3, 10][..], &[0, 13][..]),
                (&[2, 11], &[0]),
                (&[3, 9], &[0, 14]),
                (&[2, 10, 14], &[1]),
            ][variant],
            Self::Tresillo => [
                (&[0, 6, 12][..], &[3, 10][..]),
                (&[2, 8, 14], &[0, 6, 12]),
                (&[0, 6, 12], &[2, 9, 14]),
                (&[3, 9, 15], &[0, 6, 12]),
            ][variant],
        }
    }

    pub(super) fn answer(self, finger: usize, turn: bool) -> u16 {
        let alternate = finger & 1 == 1;
        pattern(match (self, turn, alternate) {
            (Self::Octaves, true, _) => &[1, 5, 10, 13],
            (Self::Octaves, _, true) => &[2, 6, 11],
            (Self::Octaves, _, false) => &[3, 7, 12],
            (Self::Skip, true, _) => &[3, 10, 15],
            (Self::Skip, _, true) => &[3, 11],
            (Self::Skip, _, false) => &[1, 7],
            (Self::Hold, true, _) => &[0, 11],
            (Self::Hold, _, true) => &[6],
            (Self::Hold, _, false) => &[2],
            (Self::Tresillo, true, _) => &[0, 6, 12],
            (Self::Tresillo, _, true) => &[3, 9, 14],
            (Self::Tresillo, _, false) => &[2, 8],
        })
    }

    // Attack and intensity are separate. The same bassist can pluck near
    // the bridge or let a stopped note open without a sharp transient.
    pub(super) fn touch(self, step: u8, first: bool, pressure: f32) -> f32 {
        let accent = match self {
            Self::Octaves if first => 1.01,
            Self::Octaves => 0.79,
            Self::Skip if step % 4 == 3 => 0.98,
            Self::Skip => 0.69,
            Self::Hold => 0.56,
            Self::Tresillo if step.is_multiple_of(6) => 0.90,
            Self::Tresillo => 0.68,
        };
        accent + 0.17 * pressure
    }

    pub(super) fn chord_colour(self, open: f32, first: bool) -> f32 {
        match self {
            Self::Octaves => 0.92 * open + 0.07,
            Self::Skip => {
                if first {
                    0.78 * open
                } else {
                    open
                }
            }
            Self::Hold => 0.48 * open + 0.06,
            Self::Tresillo => {
                if first {
                    open
                } else {
                    0.71 * open
                }
            }
        }
    }

    pub(super) fn keyboard_length(self, first: bool, last: bool, beat: u32) -> u8 {
        match self {
            Self::Octaves => {
                if first {
                    12
                } else {
                    8
                }
            }
            Self::Skip => {
                if last {
                    10
                } else {
                    12
                }
            }
            Self::Hold => {
                if first {
                    [16, 12, 16, 12][beat as usize]
                } else {
                    8
                }
            }
            Self::Tresillo => {
                if first || last {
                    12
                } else {
                    10
                }
            }
        }
    }

    pub(super) fn bass_length(self, first: bool, strong: bool) -> u8 {
        match self {
            Self::Octaves => {
                if first || strong {
                    4
                } else {
                    2
                }
            }
            Self::Skip => {
                if first {
                    8
                } else {
                    4
                }
            }
            Self::Hold => {
                if first {
                    12
                } else {
                    8
                }
            }
            Self::Tresillo => {
                if first {
                    6
                } else {
                    4
                }
            }
        }
    }
}
