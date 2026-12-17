//! A record keeps a small, singable subject. Its transformations live in
//! musical time and don't know about players, samples or the output device.
pub mod pedal;

use crate::{
    decision::Rule,
    direction::Action,
    harmony::{Chord, Spacing, bit, in_register},
    movement::{Moment, Movement, Role},
    synth::Random,
    trace::Rank,
};

/// What remains audible when the ensemble loses its foreground?
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Ground {
    #[default]
    Cell,
    Figure,
    Pedal,
    Changes,
}

#[derive(Clone, Copy, Default)]
pub struct Development {
    pub ground: Ground,
    pub span: u32,
    pub pattern: u8,
    pub voicing: u8,
    pub tempo: u8,
    centre: i32,
    route: [u8; 4],
    subject: [i8; 6],
    rotation: u8,
    octave: u8,
}

impl Ground {
    pub fn plan(
        self,
        key: i32,
        seed: u32,
        entry: u8,
        blend: u8,
        tempo: u8,
    ) -> (Development, Movement) {
        use Ground::*;
        let mut r = Random::at(seed, 0, 0x534f_4e47);
        // Durations are in eight-bar sentences. The two withdrawals have
        // different jobs: a suspended cadence, then an unaccompanied reply.
        let mut lengths: [u8; 8] = match self {
            Figure => [1, 2, 5, 1, 4, 2, 3, 1],
            Pedal => [1, 2, 10, 2, 4, 1, 6, 1],
            Changes => [1, 3, 6, 1, 6, 1, 6, 3],
            Cell => unreachable!(),
        };
        let which = r.next() % 6;
        match which {
            0 => lengths[2] -= 1,
            1 => lengths[6] -= 1,
            2 => {
                lengths[1] += 1;
                lengths[4] -= 1;
            }
            3 => {
                lengths[3] += 1;
                lengths[2] -= 1;
            }
            4 if self == Figure => lengths[4] += 1,
            _ => {}
        }
        let span = lengths.iter().map(|&x| u32::from(x) * 8).sum::<u32>() + u32::from(blend);
        let map = Movement::develop(entry, blend, lengths);
        let centre = in_register(key + 9, 31);
        // Scale degrees in natural minor. The bass may move underneath a
        // common upper pair, or stay while the third and ninth change.
        let route = match self {
            Figure => r.choose(&[
                [0, 6, 5, 5],
                [0, 6, 5, 3],
                [0, 0, 5, 6],
                [0, 3, 5, 6],
                [0, 5, 2, 6],
            ]),
            // The low pedal stays put. The fourth and fifth trade
            // places *above* it, even across the two withdrawals.
            Pedal => r.choose(&[[0, 0, 1, 1], [0, 0, 1, 2], [0, 0, 1, 0], [0, 0, 1, 3]]),
            Changes => r.choose(&[[0, 0, 0, 3], [0, 0, 0, 0], [0, 0, 3, 0], [0, 0, 6, 3]]),
            Cell => unreachable!(),
        };
        // A start, a neighbour, an apex and an answer. Construct intervals,
        // not a library of melodies. Never regenerate the head on a return.
        let begin: i8 = r.choose(&[0, 2, 4, 4, 6]);
        let down = if begin > 3 || (begin == 2 && r.next() & 1 == 0) {
            -1
        } else {
            1
        };
        let turn = begin + down * r.choose(&[1, 1, 2, 2]);
        let reach = (turn + down * r.choose(&[1, 1, 2])).clamp(-2, 8);
        let end = r.choose(&[0, 2, 4]);
        let subject = [begin, turn, reach, turn - down, begin, end];
        (
            Development {
                ground: self,
                span,
                pattern: (r.next() % 8) as u8,
                voicing: (r.next() % 4) as u8,
                tempo,
                centre,
                route,
                subject,
                rotation: (r.next() % 4) as u8,
                octave: (r.next() % 3) as u8,
            },
            map,
        )
    }
}

impl Development {
    pub fn extended(self) -> bool {
        self.ground != Ground::Cell
    }
    fn scale(self, degree: i8) -> i32 {
        self.centre
            + 12 * i32::from(degree.div_euclid(7))
            + [0, 2, 3, 5, 7, 8, 10][degree.rem_euclid(7) as usize]
    }
    pub(crate) fn notes(self) -> [u8; 6] {
        if self.ground == Ground::Figure {
            std::array::from_fn(|i| self.figure(Moment::default(), i as u8, 0) as u8)
        } else {
            self.subject.map(|d| self.scale(d) as u8)
        }
    }
    pub fn chord(self, at: Moment, pair: usize) -> Chord {
        let mut degree = if self.ground == Ground::Pedal {
            0
        } else {
            self.route[pair] as i8
        };
        let bridge = self.ground != Ground::Pedal && at.role == Role::Space && at.offset >= 8;
        if bridge && pair == 2 {
            degree = if degree == 3 { 5 } else { 3 };
        }
        let bass = in_register(
            self.scale(degree),
            match self.ground {
                Ground::Pedal => 26,
                Ground::Changes => 28,
                _ => 30,
            },
        );
        let guide = self.scale(degree + 2);
        let support = self.scale(degree + 4);
        let color = self.scale(degree + 6);
        let mut mask = [bass, guide, support, color]
            .into_iter()
            .fold(0, |m, n| m | bit(n));
        let ninth = self.scale(degree + 8);
        if self.ground != Ground::Pedal && (ninth - bass).rem_euclid(12) == 2 {
            mask |= bit(ninth);
        }
        if degree == 0 && (self.ground != Ground::Figure || at.at >= 8) {
            mask |= bit(bass + 5);
        }
        if self.ground == Ground::Pedal && at.offset % 8 == 3 {
            // Only the passing bar licenses the minor sixth.
            mask |= bit(bass + 8);
        }
        Chord {
            bass,
            guide,
            support,
            color,
            mask,
        }
    }
    /// The contour is stated at two different rates. A longer note can
    /// take its destination from the same point that ends a rapid turn.
    pub fn goal(self, m: Moment, ordinal: usize, action: Action, register: i32) -> i32 {
        let answer = m.offset % 8 >= 4;
        let head = m.offset % 8 < 2;
        let develop = !head && !matches!(m.role, Role::Theme | Role::Recall);
        let mut idx = ordinal % self.subject.len();
        if answer {
            idx = [2, 1, 0, 3, 4, 5][idx];
        }
        let mut degree = self.subject[idx];
        if develop && idx != 5 {
            match action {
                Action::Lift => degree += 2,
                Action::Answer => degree = 2 * self.subject[0] - degree,
                Action::Space => degree = self.subject[4],
                _ => {}
            }
        }
        if answer && idx == 5 && m.role == Role::Recall {
            degree = 0;
        }
        // Transpose the complete phrase, not its individual pitches.
        // Centre the contour so upper entries can still rise and low
        // entries still have somewhere to resolve.
        let centre = register + 7;
        let median = self.scale(self.subject[0]) + self.scale(self.subject[2]);
        let shift = (2 * centre - median + 12).div_euclid(24) * 12;
        self.scale(degree) + shift
    }
    /// Arc over the whole eight-bar sentence. Preserve the head at each
    /// return, develop the answer through a neighbouring register. The
    /// final breath settles before the downbeat of a new harmonic pair.
    pub fn arc(self, m: Moment, ordinal: usize, action: Action, register: i32) -> i32 {
        let run = m.offset / 8;
        let relative = m.offset % 8;
        let start = self.goal(m, ordinal, action, register);
        let shift = if run == 0 && relative < 2 || matches!(m.role, Role::Recall) && m.offset < 2 {
            0
        } else {
            let direction = if self.subject[2] > self.subject[0] {
                1
            } else {
                -1
            };
            let phase = (run + self.rotation) % 4;
            let expand = match m.role {
                Role::Recall | Role::Crest => 2,
                Role::Rise if run > 1 => 1,
                Role::Suspend | Role::Space => -2,
                _ => 0,
            };
            let motion = match relative {
                0 | 1 => [0, 2, 3, -2][usize::from(phase)],
                2 | 3 => {
                    if action == Action::Space {
                        -2
                    } else {
                        direction * 2
                    }
                }
                4 | 5 => [3, -2, 0, 5][usize::from(phase)],
                _ => -3 * direction,
            };
            motion + expand
        };
        let mut target = start + shift;
        let floor = register;
        let high = register + 16;
        // Reflect at the edge instead of repeating the highest playable key.
        if target > high {
            target = high - (target - high);
        }
        if target < floor {
            target = floor + (floor - target);
        }
        target
    }
    /// Develop the same intervallic head over four bars. Keep the
    /// target in scale degrees until the last operation so a descent
    /// can run through a third or a seventh, not just alternate two keys.
    pub fn song(self, m: Moment, index: usize, action: Action, centre: i32) -> i32 {
        let [start, turn, peak, _, _, end] = self.subject;
        let dir = (peak - start).signum();
        let offset = m.offset % 8;
        let period = (m.offset / 8 + self.rotation) % 4;
        let response = offset >= 4;
        let call = [start, turn, peak, peak + dir, peak - dir, end];
        let answer = [peak, turn, start, start - dir, start - 2 * dir, end];
        let mut degree = if response { answer[index] } else { call[index] };
        let development = offset >= 2 || m.offset >= 8;
        if development {
            let shift = if response {
                [2, -1, -2, 0]
            } else {
                [0, 1, 2, -1]
            };
            degree += shift[period as usize];
            if offset % 4 >= 2 {
                degree += match action {
                    Action::Answer => -2 * dir,
                    Action::Lift => 2,
                    Action::Space => -2,
                    _ => dir,
                };
            }
            if matches!(m.role, Role::Crest | Role::Recall) && m.offset >= 16 {
                degree += 2;
            }
        }
        let target = self.scale(degree);
        let middle = self.scale(start) + self.scale(peak);
        target + (2 * centre - middle + 12).div_euclid(24) * 12
    }
    /// A second statement climbs before it releases. Move the whole
    /// contour together, not just the loudest note. The last two bars
    /// recover the register of the question for the next breath.
    pub fn reprise(self, m: Moment, index: usize, action: Action, register: i32) -> i32 {
        let mut target = self.song(m, index, action, register);
        let rise = m.role == Role::Recall || m.offset >= 32;
        let step = m.offset % 8;
        if step < 6 && rise && m.role != Role::Suspend {
            target += if step < 4 { 7 } else { 3 };
        } else if step < 2 && m.offset >= 16 {
            target += 3;
        }
        target
    }
    /// Direct strokes only. Repetitions in the echo have neither a new key
    /// attack nor an independent source of pitch or randomness.
    pub fn figure(self, m: Moment, index: u8, lift: u8) -> i32 {
        let i = (index + self.rotation) as usize % 4;
        let mut order =
            [[0, 2, 4, 6], [0, 4, 2, 6], [4, 2, 0, 6], [0, 2, 6, 4]][self.voicing as usize];
        if m.at % 8 >= 6 && self.pattern & 1 != 0 {
            order.swap(2, 3);
        }
        let mut degree = order[i];
        if degree == 0 && (index >= 4 || m.at % 4 == self.octave + 1) {
            degree = 7;
        }
        let base = in_register(self.centre, 47);
        base + self.scale(degree) - self.centre + 12 * i32::from(lift)
    }
}

impl Chord {
    /// Find the grip *under* a sung note. A third and seventh may stay
    /// across a bass change. Avoid duplicating the top at the octave,
    /// or obscuring a low solo with another key near the same pitch.
    pub fn under(self, top: i32, previous: [i32; 3], space: Spacing) -> crate::trace::Voicing {
        let mut best = crate::trace::Voicing::from_previous(previous);
        best.top = top as f32;
        let floor = 46.max(self.bass + 10);
        let notes = |n: &i32| self.contains(*n) && bit(*n) != bit(top) && space.clear(*n);
        for mid in (floor..=top - 3).filter(notes) {
            for lo in std::iter::once(0).chain((floor..=mid - 3).filter(notes)) {
                if lo != 0 && (mid - lo > 10 || (mid - lo == 3 && lo < 50)) {
                    continue;
                }
                let tones = bit(mid) | bit(top) | if lo == 0 { 0 } else { bit(lo) };
                let mut cost = 22 * i32::from(tones & bit(self.guide) == 0)
                    + 14 * i32::from(tones & bit(self.color) == 0)
                    + 17 * i32::from(lo == 0)
                    + 8 * i32::from(
                        (bit(mid) | if lo == 0 { 0 } else { bit(lo) }) & bit(self.bass) != 0,
                    )
                    + (top - mid - 5).abs();
                if lo != 0 {
                    cost += (top - lo - 11).abs() + (mid - lo - 5).abs();
                }
                for (n, old) in [lo, mid].into_iter().zip(previous) {
                    if n > 0 && old > 0 {
                        let d = (n - old).abs();
                        cost += 2 * d + 2 * (d - 5).max(0);
                    }
                }
                best.offer([lo, mid, top], cost);
            }
        }
        best
    }
}

/// One search for both what is played and the inspector. A fixed point
/// wins ties at the head of a phrase. Else prefer a reachable continuation.
pub fn resolve(
    c: Chord,
    range: std::ops::RangeInclusive<i32>,
    goal: i32,
    prior: i32,
    guard: Spacing,
    anchor: bool,
) -> Rank {
    let mut best = Rank::search(
        if anchor {
            Rule::Landmark
        } else {
            Rule::Develop
        },
        range,
        goal,
        prior,
    )
    .select(c, guard, |n| {
        let motion = if prior == 0 || anchor {
            0
        } else {
            (n - prior).abs()
        };
        5 * (n - goal).abs()
            + motion
            + 7 * (motion - 5).max(0)
            + if !anchor && n == prior { 19 } else { 0 }
    });
    best.original = goal as f32;
    best.interval = if prior > 0 {
        best.pitch - prior as f32
    } else {
        0.
    };
    best
}
