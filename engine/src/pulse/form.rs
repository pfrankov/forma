//! Section dynamics and the primary rhythm, including written repeats.
use super::{Chord, Style, Track};

#[derive(Clone, Copy, Debug)]
pub struct Answer {
    pub at: u8,
    pub source: u8,
    // None repeats the last sounding note. A signed target asks the same
    // player to resolve to a different member of the current chord.
    pub turn: Option<i32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub low_only: bool,
    pub rest: bool,
    pub response: Option<Answer>,
    pub filter: f32,
    pub strength: f32,
    pub gate: f32,
    pub sustain: u8,
}

impl Form {
    pub const OPEN: Self = Self {
        low_only: false,
        rest: false,
        response: None,
        filter: 0.,
        strength: 1.,
        gate: 1.,
        sustain: 0,
    };
    pub fn write(tr: &mut Track, blending: bool, amount: f32) -> Self {
        let age = tr.age;
        let i = age % 8;
        let period = tr.material(age);
        let mut form = Self::OPEN;
        if blending {
            // Leave spectral room for the incoming groove. The departing
            // synth's delay crosses the barline after its fingers lift.
            form.filter = -0.44 * (1. - amount);
            form.strength = 0.48 + 0.52 * amount;
            form.gate = 0.58 + 0.42 * amount;
            if amount < 0.64 && tr.keys.count_ones() > 2 {
                tr.keys &= 0x0fff;
            }
            return form;
        }
        let offset = (age / 32 % 3) as f32;
        let arc = ((i as f32 + offset) * 0.47).sin();
        match period {
            0 => {
                form.filter = -0.065 + 0.10 * arc;
                form.gate = 0.92;
            }
            1 => {
                form.filter = 0.11 * arc;
                form.gate = 1. + 0.32 * arc;
            }
            2 => {
                form.filter = 0.02 + 0.08 * arc;
                form.gate = 1.24;
            }
            _ if i < 4 => {
                form.filter = -0.16;
                form.gate = 1.67;
                form.strength = 0.83;
                if i % 2 == 1 {
                    tr.keys = 0;
                }
            }
            _ => {
                form.filter = 0.09;
                form.gate = 1.13;
            }
        }
        if period == 1 && i == 7 || period == 3 && i == 3 {
            tr.keys = 0;
            if tr.style != Style::Deep {
                tr.bass = (1 << 2) | (1 << 6) | (1 << 10) | (1 << 13);
            }
        }
        if let Some(turn) = tr.deep_turn() {
            tr.bass = turn.bass;
        }
        use crate::direction::Action;
        match tr.direction().action {
            Action::Answer => {
                form.gate *= 0.81;
                form.filter += 0.11;
            }
            Action::Lift => {
                form.filter += 0.17;
                form.strength *= 1.09;
            }
            Action::Space => {
                form.gate *= 1.32;
                form.filter -= 0.21;
                form.strength *= 0.78;
            }
            Action::Return => {
                form.gate *= 0.93;
                form.filter += 0.07;
            }
            _ => {}
        }
        // In the second bar, answer the original opening more slowly.
        // Preserve the ordinal numbers of all surviving pitches. Only
        // give up a note after a weak attack with room to carry it.
        if tr.style == Style::Minimal
            && i % 4 == 1
            && tr.keys.count_ones() >= 4
            && tr.direction().action != Action::Lift
        {
            let after_first = tr.keys & (tr.keys - 1);
            let second = after_first.trailing_zeros();
            let rest = after_first & (after_first - 1);
            let third = rest.trailing_zeros();
            if second % 4 >= 2 && third - second <= 4 {
                tr.keys &= !(1 << third);
            }
        }
        form.low_only =
            tr.keys == 0 && (tr.style != Style::Dub || i == 7 || (period == 3 && i < 4));
        // Let the hook's last sounding note answer in the space it
        // leaves. Keep the same player and position in the stereo field.
        if !tr.mechanical()
            && (matches!(period, 1 | 2) && matches!(i, 3 | 5)
                || tr.direction().action == Action::Answer && i % 4 == 2)
            && tr.direction().action != Action::Space
            && tr.keys & 0x00ff != 0
        {
            tr.keys &= 0x00ff;
            let last = 15 - tr.keys.leading_zeros() as u8;
            form.response = Some(Answer {
                at: (last + 6).max(10),
                source: last,
                turn: if tr.direction().action == Action::Answer {
                    Some(if tr.program.motif.is_multiple_of(2) {
                        3
                    } else {
                        -3
                    })
                } else {
                    None
                },
            });
        }
        form
    }

    pub fn attacks(self, tr: &Track) -> u16 {
        tr.keys | self.response.map_or(0, |r| 1 << r.at)
    }

    pub fn reply(
        self,
        s: u8,
        style: Style,
        chord: Chord,
        pitch: i32,
    ) -> Option<(Style, i32, crate::trace::Rank)> {
        let Answer { at, turn, .. } = self.response?;
        if at != s {
            return None;
        }
        debug_assert!(chord.contains(pitch) && pitch > 0);
        if let Some(distance) = turn {
            let note = neighbour(chord, pitch, distance, style);
            return Some((style, note.note(), note));
        }
        Some((style, pitch, Default::default()))
    }
}

pub(super) fn neighbour(
    chord: Chord,
    pitch: i32,
    distance: i32,
    style: Style,
) -> crate::trace::Rank {
    let goal = pitch + distance;
    let ceiling = if style == Style::Minimal { 70 } else { 78 };
    let mut c = chord;
    c.mask &= !crate::harmony::bit(pitch);
    crate::trace::Rank::search(
        crate::decision::Rule::Neighbour,
        (pitch - 5).max(47)..=(pitch + 5).min(ceiling),
        goal,
        pitch,
    )
    .select(c, Default::default(), |n| {
        4 * (n - goal).abs() + (n - pitch).abs()
    })
}
