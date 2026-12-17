//! Bass notes shared by the keyboard planner, the player and the inspector.
use super::{Mix, Pulse, Random, Style, Track, phrasing::Part};
use crate::instruments::Strike;

// Pitches and weights are fixed before either hand plays. Keep tempo,
// expression and the sound of the pluck live until the actual onset.
#[derive(Clone, Copy, Default)]
pub(super) struct BassNote {
    pub pitch: i32,
    weight: f32,
    rule: u8,
    solo: bool,
}

impl Pulse {
    pub(super) fn score_bass(&mut self) {
        let primary = self.primary();
        let mut mask = self.sequence.bass;
        self.low_line.fill(BassNote::default());
        while mask != 0 {
            let s = mask.trailing_zeros() as u8;
            mask &= mask - 1;
            let (mut pitch, mut weight, mut rule) = primary.low_note(s, self.chord);
            let solo = self.form.low_only && !self.form.rest && primary.deep_turn().is_none();
            if solo {
                rule = 7;
                let root = self.chord.bass;
                (pitch, weight) = match s {
                    2 => (root, 1.),
                    6 => (root, 0.90),
                    10 => (self.chord.support, 0.75),
                    _ => (root, 0.78),
                };
            }
            if self.refrain.low == s + 1 {
                pitch = self.refrain.bass(self.chord);
                weight = 0.79;
                rule = 10;
            } else if let Some((_, _, answer)) =
                self.refrain.foundation.filter(|(at, _, _)| *at == s)
            {
                pitch = answer;
                weight = if self.refrain.middle.is_some() {
                    0.99
                } else {
                    0.86
                };
                rule = 15;
            } else if let Some((_, _, inside)) = self.refrain.middle.filter(|(at, _, _)| *at == s) {
                pitch = inside;
                weight = 0.97;
                rule = 17;
            } else if let Some(approach) = self.pickup(s) {
                pitch = approach;
                weight = 0.74;
                rule = 11;
            }
            if primary.style == Style::House && pitch == self.chord.bass + 12 {
                if primary.octave && rule == 13 {
                    weight *= 0.76;
                } else {
                    pitch = self.chord.bass;
                    weight *= 0.90;
                    rule = 16;
                }
            }
            self.low_line[usize::from(s)] = BassNote {
                pitch,
                weight,
                rule,
                solo,
            };
        }
    }

    // During a statement, one repeated low pulse can catch a passing
    // colour of the melody. Only double a step already held over it,
    // and never replace a kick anchor, written approach or octave.
    pub(super) fn join_bass(&mut self) {
        let tr = self.current;
        if self.next.is_some()
            || !tr.age.is_multiple_of(4)
            || self.refrain.origin() != 0
            || self.manual.attacks.count_ones() < 2
            || self.form.response.is_some()
            || self.history > 0
            || !matches!(
                tr.moment.role,
                crate::movement::Role::Theme
                    | crate::movement::Role::Recall
                    | crate::movement::Role::Rise
                    | crate::movement::Role::Crest
            )
        {
            return;
        }
        let pulses = self.sequence.bass & !self.sequence.bass.isolate_lowest_one() & 0x2eee;
        for s in 1..14u8 {
            if pulses & (1 << s) == 0
                || self.manual.attacks & (1 << s) != 0
                || self.accent.is_some_and(|a| a.at == s || a.resolve == s)
                || crate::rhythm::gap(self.sequence.bass, s) < 2
            {
                continue;
            }
            // Keep every low note the keyboard planner already used to
            // choose a subsequent pitch. There is no second pass over it.
            let until = s + crate::rhythm::gap(self.sequence.bass, s);
            if (s + 1..until).any(|at| {
                self.manual
                    .at(at)
                    .is_some_and(|k| k.ranks[0].kind == crate::decision::Rule::Thread as u8 as f32)
            }) {
                continue;
            }
            let note = &mut self.low_line[s as usize];
            if note.rule != 6 || note.pitch != self.chord.bass {
                continue;
            }
            let Some(from) = (self.manual.attacks & ((1 << s) - 1)).checked_ilog2() else {
                continue;
            };
            let key = self.manual.at(from as u8).unwrap().top();
            let lag = s - from as u8;
            let pitch = super::in_register(key.pitch, (self.chord.bass - 4).max(29));
            if lag > 2
                || key.mark.units < lag * 2 + 3
                || !(3..=7).contains(&pitch.abs_diff(note.pitch))
                || pitch > 43
                || key.pitch - pitch < 12
                || ![self.chord.guide, self.chord.support]
                    .iter()
                    .any(|n| (pitch - n).rem_euclid(12) == 0)
            {
                continue;
            }
            self.sequence.join_from = from as u8 + 1;
            note.rule = 18;
            note.pitch = pitch;
            note.weight *= 0.92;
            break;
        }
    }

    pub(super) fn low(
        &self,
        s: u8,
        primary: Track,
        m: Mix,
        quarter: f32,
        mut bass: Random,
    ) -> Option<(Strike, u8)> {
        if self.lines.write {
            return self.lines.low[s as usize];
        }
        if self.sequence.bass & (1 << s) == 0 {
            return None;
        }
        let BassNote {
            pitch,
            mut weight,
            rule,
            solo,
        } = self.low_line[usize::from(s)];
        let mut line = Part::bass(primary, s, weight, self.accent, solo);
        // A repeated root on the weak division is the release of the
        // preceding stroke. Let it sustain under a resting right hand,
        // but keep the original short touch under a new attack.
        let prior = (self.sequence.bass & ((1 << s) - 1)).checked_ilog2();
        let rebound = rule == 6
            && !solo
            && self.next.is_none()
            && prior.is_some_and(|at| self.low_line[at as usize].pitch == pitch)
            && matches!(
                line.value.art,
                crate::rhythm::Art::Short | crate::rhythm::Art::Line
            );
        if rebound {
            let room = crate::rhythm::gap(self.sequence.bass, s);
            let free = (self.sequence.harmony | self.sequence.figure) >> s & 0b111 == 0;
            if free && room >= 4 && primary.style == Style::Minimal {
                line.value = crate::rhythm::Value::new(
                    if primary.age.is_multiple_of(2) { 8 } else { 4 },
                    crate::rhythm::Art::Line,
                );
            }
            weight *= if free { 0.83 } else { 0.68 };
        }
        if rule == 15 && self.refrain.middle.is_some() && line.value.art != crate::rhythm::Art::Sync
        {
            // Let the last note carry through the empty beat. Always
            // release it in time for the next planned bass attack.
            let available = crate::rhythm::gap(primary.bass, s) * 2;
            line.value.units = line.value.units.max(crate::rhythm::fit(8, available));
        }
        let time = line.play(s, quarter, self.swing);
        weight *= line.weight;
        let velocity = if primary.style == Style::House {
            let first = primary.bass.trailing_zeros() == u32::from(s);
            (weight * primary.house_feel().touch(s, first, primary.shape)).min(1.12)
        } else {
            weight
        };
        // The low player's weak division is quieter than its anchor.
        let touch = if matches!(rule, 15 | 17) {
            1.
        } else if primary.bass_pickups & (1 << s) != 0 {
            0.71
        } else {
            1.
        };
        let gain = 0.061 * touch * weight * (0.86 + 0.23 * m.energy) * (0.93 + 0.13 * bass.unit());
        Some((
            Strike {
                mark: time.note,
                pitch,
                level: gain,
                velocity,
                seconds: time.seconds,
                colour: (0.17
                    + 0.46 * primary.grit
                    + 0.23 * primary.shape
                    + 0.31 * (m.light - 0.5))
                    .clamp(0., 1.),
                pan: 0.,
            },
            rule,
        ))
    }
}
