//! Remember what was played, independently of key, register and timbre.
//! Compare the two hands only during the first eight bars out of a blend.
use super::{Form, Track, refrain::Refrain};

const HISTORY: usize = 96;
type Phrase = [Attacks; 8];

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
struct Attacks {
    bass: u16,
    keys: u16,
}

impl Attacks {
    fn from(track: &Track, form: Form) -> Self {
        Self {
            bass: track.bass,
            keys: form.attacks(track),
        }
    }

    // Preserve the first attack, the number of notes and every quarter
    // note. Move one pickup by at most three sixteenths. Prefer to answer
    // a key in a gap, without crowding its attack or another bass note.
    fn move_pickup(self, late: bool, delay: bool) -> u16 {
        let first = self.bass.trailing_zeros();
        let mut best = (i32::MAX, self.bass);
        for from in 4i32..16 {
            if from as u32 <= first || self.bass & (1 << from) == 0 || from % 4 == 0 {
                continue;
            }
            let rest = self.bass ^ (1 << from);
            let blocked = rest | (rest << 1) | (rest >> 1) | self.keys | 0x111f;
            for to in (from - 3).max(5)..=(from + 3).min(15) {
                let slot = 1 << to;
                if from == to || blocked & slot != 0 || to as u32 <= first {
                    continue;
                }
                let cost = 3 * (to - from).abs()
                    + 7 * i32::from((to > from) != delay)
                    + 2 * i32::from(self.keys & (slot >> 1) == 0)
                    + if late { 15 - from } else { from - 4 };
                if cost < best.0 {
                    best = (cost, rest | slot);
                }
            }
        }
        best.1
    }
}

// A three-bar answer. The keyboard releases the end of the call,
// then answers the displaced bass twice, in contrary directions.
// Leave a single-note hook intact.
fn turn(track: &mut Track, form: &mut Form, bar: usize, pattern: u8) {
    let original = Attacks::from(track, *form);
    let delay = pattern & 1 != 0;
    let reverse = pattern & 2 != 0 && bar == 1;
    track.bass = original.move_pickup(pattern & 4 != 0, delay ^ reverse);
    if original.keys.count_ones() < 2 {
        return;
    }
    let latest = 15 - original.keys.leading_zeros() as u8;
    let keys = original.keys ^ (1 << latest);
    let source = 15 - keys.leading_zeros() as u8;
    if bar == 0 {
        track.keys = keys;
        form.response = None;
        return;
    }
    let after = (source + 3).max(8);
    let at = (after..=14)
        .filter(|i| *i != latest && track.bass & (1 << i) == 0 && i % 4 != 0)
        .min_by_key(|&i| {
            let lead = if delay { 13 } else { 10 };
            let answer = track.bass & (1 << (i - 1)) != 0;
            i.abs_diff(lead) + if answer { 0 } else { 3 }
        });
    if let Some(at) = at {
        track.keys = keys;
        form.response = Some(super::form::Answer {
            at,
            source,
            turn: Some(if (bar == 1) ^ delay { 3 } else { -3 }),
        });
    }
}

#[derive(Clone)]
pub struct Openings {
    played: [Phrase; HISTORY],
    tracks: [u32; HISTORY],
    pub track: u32,
    pub repeated: u32,
    next: usize,
    current: Phrase,
    position: usize,
    variation: Option<u8>,
}

impl Default for Openings {
    fn default() -> Self {
        Self {
            played: [[Attacks::default(); 8]; HISTORY],
            tracks: [0; HISTORY],
            track: 1,
            repeated: 0,
            next: 0,
            current: Phrase::default(),
            position: 0,
            variation: None,
        }
    }
}

impl Openings {
    pub fn past_opening(&self) -> bool {
        self.position > self.current.len()
    }
    pub fn cue(&mut self) {
        // A manually requested segue can leave an opening incomplete.
        self.track = self.track.saturating_add(1);
        self.repeated = 0;
        self.position = 0;
        self.variation = None;
    }

    pub fn follow(
        &mut self,
        track: &mut Track,
        form: &mut Form,
        variety: f32,
        refrain: &Refrain,
    ) -> u8 {
        let mut change = 0;
        let i = self.position;
        if i == 4 {
            self.current[4] = Attacks::from(track, *form);
            if self.played.iter().any(|p| p[..5] == self.current[..5]) {
                self.variation = self.answer_to(*track, *form, variety, refrain.clone());
            }
        }
        // Revisit the answer sixteen bars later with the contour reversed.
        if matches!(
            refrain.edit,
            super::refrain::Edit::Free | super::refrain::Edit::Restate
        ) && matches!(i, 4..=6 | 20..=22)
            && let Some(v) = self.variation
        {
            let variant = v ^ u8::from(i >= 20);
            turn(track, form, (i - 4) % 16, variant);
            change = variant + 1;
        }
        self.position += 1;
        if i < 8 {
            self.current[i] = Attacks::from(track, *form);
            if i == 7 {
                self.played[self.next] = self.current;
                self.tracks[self.next] = self.track;
                self.next = (self.next + 1) % HISTORY;
            }
        }
        change
    }

    fn answer_to(
        &mut self,
        mut track: Track,
        form: Form,
        variety: f32,
        mut refrain: Refrain,
    ) -> Option<u8> {
        // Predict three bars only when the first five match. All the
        // work is bounded; no rendering and no draws from the live RNG.
        let mut original = self.current;
        let mut bars = [(track, form); 4];
        for i in 1..4 {
            track.age += 1;
            track.arrange(variety, false);
            let mut f = Form::write(&mut track, false, 1.);
            track.line().phrase(&mut track, &mut f);
            refrain.intervention(&mut track, &mut f, false);
            original[i + 4] = Attacks::from(&track, f);
            bars[i] = (track, f);
        }
        let index = self.played.iter().position(|a| a == &original)?;
        self.repeated = self.tracks[index];
        // The motif and the formal route determine the preferred answer,
        // independently of style colour or the sound of the kit.
        let start = track.program.motif ^ (track.program.form / 4);
        (0..8).map(|n| n ^ start).find(|&pattern| {
            let mut changed = original;
            for (i, (mut t, mut f)) in bars[..3].iter().copied().enumerate() {
                turn(&mut t, &mut f, i, pattern);
                changed[4 + i] = Attacks::from(&t, f);
            }
            !self.played.contains(&changed)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pulse::Style;
    use crate::{pulse::program::Memory, synth::Random};

    #[test]
    fn only_complete_phrases_survive_and_old_slots_are_reused() {
        let mut history = Openings::default();
        let mut r = Random::new(123);
        let program = Memory::default().next(&mut r);
        let mut tr = Track::new(
            Style::Dub,
            34,
            &mut r,
            program,
            crate::movement::Movement::pulse(48, 16, 0, 0),
        );
        let mut form = Form::OPEN;
        tr.bass = 1 << 2;
        tr.keys = 1 << 7;
        for _ in 0..7 {
            history.follow(&mut tr, &mut form, 0.7, &Refrain::default());
        }
        history.cue();
        assert_eq!(history.next, 0);
        for id in 0..=HISTORY {
            tr.keys = 1 + id as u16;
            for _ in 0..8 {
                history.follow(&mut tr, &mut form, 0.7, &Refrain::default());
            }
            history.cue();
        }
        assert_eq!(history.next, 1);
        assert_eq!(history.played[0][0].keys, 1 + HISTORY as u16);
        assert!(history.played.iter().all(|p| p[0].keys > 1));
    }
}
