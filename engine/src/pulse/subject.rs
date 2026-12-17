//! One subject belongs to the record. Its pitches are stable in the key,
//! not offsets restarted from a different bass note in every two bars.
//! A phrase has a two-bar head, a related reply, continuation and cadence.
//! Only the final step quantizes a target to the actual shared harmony.
use super::{Style, Track};
use crate::{
    decision::Rule,
    harmony::{Chord, in_register},
    trace::Rank,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Method {
    Riff,
    Arch,
    Pedal,
    Period,
}

#[derive(Clone, Copy)]
pub(super) struct Subject {
    pub method: Method,
    pitches: [i32; 6],
    pub sung: [i32; 2],
}

impl Method {
    pub fn opening(style: Style, rhythm: u8, motif: u8) -> Self {
        use Method::*;
        (match style {
            Style::Minimal => [Riff, Arch, Period, Pedal],
            Style::Dub => [Pedal, Period, Arch, Riff],
            Style::Deep => [Arch, Period, Pedal, Riff],
            Style::House => [Period, Riff, Pedal, Arch],
        })[((motif + rhythm / 4 + rhythm % 4 + 2) % 4) as usize]
    }
}
impl Subject {
    pub fn compose(style: Style, key: i32, p: super::program::Program) -> Self {
        let method = Method::opening(style, p.rhythm, p.motif);
        // Five sung pitches around a tonal centre, and an alternate high
        // point. Avoid a routine root-third-fifth arpeggio in either hand.
        let shape = [
            [0, 3, 2, -2, 0, 7],
            [3, 2, 0, 3, -2, 5],
            [0, -2, -5, -2, 0, 3],
            [2, 7, 3, 0, 2, 10],
            [7, 3, 2, 0, 3, 10],
            [0, 3, 7, 2, 0, 10],
            [3, 7, 5, 2, 3, 10],
            [2, 0, -2, -5, 0, 3],
        ][p.motif as usize];
        // Fold the whole range together. Never fold an isolated high
        // point down an octave, or double a low neighbour at the floor.
        let low = *shape.iter().min().unwrap();
        let register = if style == Style::Minimal { 47 } else { 54 };
        let root = in_register(key + 9, register - low);
        Self {
            method,
            pitches: shape.map(|n| root + n),
            sung: [0; 2],
        }
    }

    pub(super) fn head(&self) -> [u8; 6] {
        self.pitches.map(|p| p as u8)
    }
    pub fn contrast(&mut self, last: Self) {
        use Method::*;
        if self.method == last.method {
            self.method = match last.method {
                Arch => Pedal,
                Pedal => Period,
                Period => Riff,
                Riff => Arch,
            };
        }
    }

    pub fn intent(self, tr: &Track) -> usize {
        // A record's reprise and its opening have the same two-bar head.
        // The last part pulls back before a mix. A lift expands the
        // contour, rather than admitting another simultaneous lead.
        use crate::movement::Role;
        let age = tr.age % 8;
        if tr.moment.at >= 8 && tr.moment.role == Role::Recall && tr.moment.offset < 2 {
            return tr.moment.offset as usize;
        }
        age as usize
    }

    pub fn rhythm(self, tr: &Track, available: u16) -> u16 {
        use Method::*;
        if available.count_ones() <= 1 {
            return available;
        }
        let position = self.intent(tr);
        let head = available.isolate_lowest_one();
        let tail = 1u16 << (15 - available.leading_zeros());
        let inside = available & !(head | tail);
        let second = inside.isolate_lowest_one();
        let open = tr.age < 8 || tr.shape < 0.6;
        let cadence = position == 7;
        let question = position == 3;
        let close = tail.trailing_zeros() - head.trailing_zeros() <= 3;
        let strong = match self.method {
            Arch => !matches!(position, 1 | 3 | 7),
            Riff => !matches!(position, 3 | 7),
            Pedal => matches!(position, 4 | 6) && !open,
            Period => matches!(position, 0 | 2 | 4 | 6),
        };
        if cadence && (open || tr.style == Style::Dub)
            || self.method == Pedal && matches!(position, 0 | 2 | 5 | 7)
        {
            return head;
        }
        if !strong || question {
            return if close || tail.trailing_zeros() >= 14 && !matches!(self.method, Riff | Period)
            {
                head
            } else {
                head | tail
            };
        }
        // Keep the pickup and let the following syllable sing. Avoid
        // consecutive sixteenths except for the approach to a crest.
        let middle = if self.method == Arch && inside != 0 {
            1 << (15 - inside.leading_zeros())
        } else {
            second
        };
        let room = middle != 0
            && middle.trailing_zeros() >= head.trailing_zeros() + 2
            && middle.trailing_zeros() + 3 <= tail.trailing_zeros();
        if room && (tr.style != Style::Dub || !open) {
            head | middle | tail
        } else if close {
            head
        } else {
            head | tail
        }
    }

    pub(super) fn target(self, tr: &Track, ordinal: usize) -> (i32, i32) {
        use Method::*;
        let i = self.intent(tr);
        // Numbers identify functions in the SAME phrase, not MIDI notes.
        // Two ways of closing let a question remain recognisable at rest.
        let score = match self.method {
            Riff => [
                [0, 1, 2, 3],
                [0, 1, 3, 2],
                [0, 1, 2, 3],
                [1, 4, 0, 4],
                [0, 1, 5, 2],
                [2, 1, 3, 4],
                [0, 1, 2, 3],
                [3, 4, 0, 4],
            ],
            Arch => [
                [0, 1, 2, 3],
                [2, 3, 1, 2],
                [0, 1, 2, 1],
                [3, 1, 2, 0],
                [1, 2, 5, 2],
                [5, 2, 1, 0],
                [2, 1, 3, 4],
                [4, 0, 1, 4],
            ],
            Pedal => [
                [0, 0, 1, 0],
                [0, 3, 1, 0],
                [0, 0, 1, 0],
                [3, 1, 2, 1],
                [1, 2, 5, 1],
                [5, 2, 1, 0],
                [2, 3, 1, 0],
                [0, 4, 1, 0],
            ],
            Period => [
                [0, 1, 2, 3],
                [3, 1, 0, 1],
                [0, 1, 2, 3],
                [2, 3, 1, 0],
                [0, 1, 2, 3],
                [3, 1, 0, 2],
                [1, 3, 4, 0],
                [4, 0, 1, 4],
            ],
        };
        let place = ordinal.min(3);
        let previous = if place > 0 {
            score[i][place - 1]
        } else if i == 0 {
            0
        } else {
            score[i - 1][1]
        };
        let mut target = self.pitches[score[i][place]];
        use crate::{direction::Action, movement::Role};
        let lift = tr.direction().action == Action::Lift || tr.moment.role == Role::Crest;
        if (4..7).contains(&i) && place > 0 && lift && target == self.pitches[2] {
            target = self.pitches[5];
        }
        if tr.moment.at >= 8
            && matches!(tr.moment.role, Role::Response | Role::Rise)
            && i % 2 == 1
            && i != 7
            && place > 0
        {
            target = (self.pitches[0] + self.pitches[2] - target)
                .clamp(self.pitches[0] - 7, self.pitches[0] + 7);
        }
        (target, self.pitches[previous])
    }

    pub fn line(self, tr: &Track, s: u8, chord: Chord) -> Rank {
        let order = (tr.written & ((1 << s) - 1)).count_ones() as usize;
        let (goal, anchor) = self.target(tr, order);
        let [last, prior] = self.sung;
        let near = if last == 0 { anchor } else { last };
        let minimal = tr.style == Style::Minimal;
        let range = if minimal { 47..=70 } else { 52..=76 };
        let rule = if minimal { Rule::Cell } else { Rule::Answer };
        let ending = self.intent(tr) == 7;
        let strong = order == 0 && self.intent(tr).is_multiple_of(2);
        let weight = if strong { 8 } else { 5 };
        let pedal = self.method == Method::Pedal && self.intent(tr) < 3;
        let repeat =
            if last == 0 || pedal || strong && (self.method != Method::Pedal || last != prior) {
                0
            } else if last == prior {
                25
            } else if last != goal || anchor != goal {
                16
            } else {
                4
            };
        let mut choice =
            Rank::search(rule, range, goal, near).select(chord, Default::default(), |n| {
                let step = (n - near).abs();
                let tension = if ending && (n - chord.bass).rem_euclid(12) == 2 {
                    8
                } else {
                    0
                };
                weight * (n - goal).abs()
                    + step
                    + 4 * (step - 5).max(0)
                    + tension
                    + if n == last { repeat } else { 0 }
            });
        choice.weight = weight as f32;
        choice.repeat = repeat as f32;
        choice.prior = prior as f32;
        choice
    }
}

impl Track {
    pub fn cell(&self, s: u8, chord: Chord, planned: Option<Rank>) -> (i32, f32, Rank) {
        let rank = planned.unwrap_or_else(|| self.subject.line(self, s, chord));
        let i = (self.written & ((1 << s) - 1)).count_ones() as usize;
        let power = [1., 0.84, 0.89, 0.69][i.min(3)];
        (rank.note(), power, rank)
    }
    pub fn answer(
        &self,
        s: u8,
        c: Chord,
        notes: [i32; 3],
        planned: Option<Rank>,
    ) -> ([Option<i32>; 3], Rank) {
        use Method::*;
        let order = (self.written & ((1 << s) - 1)).count_ones();
        let leader = planned.unwrap_or_else(|| self.subject.line(self, s, c));
        let top = leader.note();
        let pos = self.subject.intent(self);
        let sparse = self.style == Style::Deep && self.registration() == 1;
        let first = order == 0;
        let long = self.style == Style::House && self.house_feel() == super::house::Feel::Hold;
        let voices = match self.style {
            Style::Dub if first && (pos.is_multiple_of(2) || self.subject.method == Pedal) => 3,
            Style::Dub => 2,
            _ if sparse && (!first || pos % 2 == 1) => 1,
            _ if first && (long || pos.is_multiple_of(2) && self.subject.method != Riff) => 3,
            _ if first && self.subject.method != Arch
                || order == 1 && self.subject.method == Period && pos == 3 =>
            {
                2
            }
            _ => 1,
        };
        // The anchor is always audible at the top. Retain common tones
        // under it and omit support if a close voicing would crowd it.
        let mut line = [None, None, Some(top)];
        let mut ceiling = top;
        for slot in (3 - voices..2).rev() {
            let desired = notes[slot];
            let pick = (48..=ceiling - 3)
                .filter(|&n| {
                    c.contains(n)
                        && line
                            .iter()
                            .flatten()
                            .all(|&q| crate::harmony::distance(n, q) >= 2)
                })
                .min_by_key(|&n| {
                    let third = (n - c.guide).rem_euclid(12) == 0;
                    2 * (n - desired).abs() + (ceiling - n - 6).abs() - 2 * i32::from(third)
                });
            if let Some(pitch) = pick {
                line[slot] = Some(pitch);
                ceiling = pitch;
            }
        }
        (line, leader)
    }
}
