//! Capture a played head, including voicing and dynamics, then sixteen
//! optional upper pitches. A pause in the next bar stays a pause.
use super::{Chord, Form, Style, Track};
use crate::{
    decision::Rule,
    harmony::in_register,
    instruments::{Strike, club::Keyboard},
    lane::Lane,
    movement::Role,
    rhythm::{Art, Value, fit, gap},
    trace::Rank,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Edit {
    #[default]
    Free,
    Write,
    Question,
    Resolve,
    Return,
    Variation,
    Restate,
}

#[derive(Clone, Copy, Default)]
struct Entry {
    pitches: [u8; 3],
    units: u8,
    force: f32,
    velocity: f32,
}
impl Entry {
    fn top(self) -> i32 {
        *self.pitches.iter().max().unwrap() as i32
    }
}

#[derive(Default, Clone)]
pub(super) struct Refrain {
    score: [Entry; 16],
    pub tail: [u8; 16],
    pub motif: super::motif::Motif,
    pub returning: bool,
    pub completing: bool,
    pub mask: u16,
    pub source: u8,
    pub edit: Edit,
    pub omitted: u8,
    // The delayed note can belong to the second bar of the call.
    pub postponed: Option<(u8, u8)>,
    pub answer: u8,
    pub low: u8,
    // A bass answer uses the actual top note of this step of the head.
    pub foundation: Option<(u8, u8, i32)>,
    // The weak note between the first bass pulse and its answer.
    pub middle: Option<(u8, u8, i32)>,
    origin: u8,
    low_line: u16,
}
impl Refrain {
    pub fn remember(&mut self, tr: Track, part: &Lane<Keyboard>) {
        if self.mask != 0 && tr.moment.at == self.source {
            self.tail =
                std::array::from_fn(|s| part.at(s as u8).map_or(0, |k| k.top().pitch as u8));
            for (at, p) in self.tail.into_iter().enumerate() {
                self.motif.hear(1, at as u8, p);
            }
        }
        if self.mask != 0 || part.attacks == 0 {
            return;
        }
        self.low_line = tr.bass;
        self.source = tr.moment.at + 1;
        self.mask = part.attacks;
        self.edit = Edit::Write;
        for s in 0..16 {
            if let Some(k) = part.at(s) {
                let lead = k.notes.iter().flatten().max_by_key(|n| n.pitch).unwrap();
                self.motif.hear(0, s, lead.pitch as u8);
                // Finger order can differ between a struck chord and
                // its quieter answer. Revoice from the top in both cases.
                let mut pitches = k.notes.map(|v| v.map_or(0, |n| n.pitch as u8));
                pitches.sort_unstable();
                self.score[s as usize] = Entry {
                    pitches,
                    units: lead.mark.units,
                    force: lead.level,
                    velocity: lead.velocity,
                };
            }
        }
    }
    pub fn single_pickup(&self) -> bool {
        self.mask.count_ones() == 1
            && self.score[self.mask.trailing_zeros() as usize].pitches[1] == 0
            && self.tail.iter().any(|&p| p > 0)
    }
    pub fn melody(&self) -> [u8; 16] {
        self.score.map(|e| e.top() as u8)
    }
    // A short pickup belongs to the next bar. Keep those attacks
    // together when first repeating the shape over another harmony.
    pub fn tail_mask(&self) -> u16 {
        if self.mask.count_ones() != 1 {
            return 0;
        }
        self.tail
            .iter()
            .enumerate()
            .fold(0, |mask, (i, &p)| mask | (u16::from(p != 0) << i))
    }
    fn complete(tr: &mut Track, form: &mut Form, tail: u16) -> bool {
        if tr.style != Style::Deep || tail == 0 || tr.keys == 0 || tr.moment.role != Role::Theme {
            return false;
        }
        tr.keys = tail;
        tr.written = tr.keys;
        form.response = None;
        true
    }
    pub fn intervention(&mut self, tr: &mut Track, form: &mut Form, mixing: bool) {
        use Edit::*;
        if mixing || self.edit == Resolve {
            self.origin = 0;
            self.postponed = None;
        }
        self.returning = !mixing && self.edit == Return;
        self.completing =
            !mixing && self.edit == Restate && Self::complete(tr, form, self.tail_mask());
        self.edit = Free;
        self.low = 0;
        self.foundation = None;
        self.middle = None;
        self.omitted = 0;
        self.answer = 0;
        if mixing || self.mask == 0 {
            return;
        }
        let m = tr.moment;
        // Establish the call twice *before* asking the listener to
        // recognise its inversion. Do not fill deliberate bars of rest,
        // or erase an entrance which has not finished speaking.
        if m.at >= 4
            && (tr.age.is_multiple_of(4)
                || (tr.age.is_multiple_of(2)
                    && m.role == Role::Theme
                    && tr.style == Style::House
                    && tr.house_feel() == super::house::Feel::Hold
                    && self.mask.count_ones() == 2))
            && self.source <= m.at.saturating_sub(1)
            && tr.keys != 0
            && ((m.role == Role::Theme
                && tr.style != Style::Dub
                && (self.mask.count_ones() >= 2
                    || tr.style == Style::Deep && self.tail.iter().any(|&p| p != 0)))
                || (m.role == Role::Rise
                    && m.offset == 0
                    && tr.keys.count_ones() < self.mask.count_ones()
                    && self.mask.count_ones() >= 2
                    && !tr.reduced())
                || (m.role == Role::Response && m.offset == 0 && tr.style == Style::Dub)
                || (m.role == Role::Theme && m.at >= 8 && m.offset.is_multiple_of(8)))
        {
            self.edit = Restate;
            tr.keys = self.mask;
            tr.written = self.mask;
            form.response = None;
            form.low_only = false;
            form.rest = false;
            return;
        }
        if m.at < 8 {
            return;
        }
        let last = 15 - self.mask.leading_zeros() as u8;
        match m.role {
            Role::Suspend | Role::Space if m.offset == 0 && m.left >= 3 => {
                self.edit = Question;
                // With a one-note pickup the ending lives across the
                // barline. Keep that first note audible in the break.
                self.origin = m.at + 1;
                if tr.style == Style::Deep
                    && self.mask.count_ones() == 1
                    && let Some(pos) = self.tail.iter().rposition(|&p| p != 0)
                {
                    self.postponed = Some((pos as u8, self.tail[pos]));
                    tr.keys = self.mask;
                } else {
                    tr.keys = self.mask & !(1 << last);
                    self.omitted = last + 1;
                }
                // Colour one existing bass response. No extra notes in a break.
                let available = tr.bass & !tr.keys & 0xffc0;
                if let Some(at) = (6..16u8)
                    .filter(|i| available & (1 << i) != 0)
                    .min_by_key(|i| i.abs_diff(last))
                {
                    self.low = at + 1;
                }
            }
            Role::Suspend | Role::Space if self.origin != 0 && m.at + 1 == self.origin + 2 => {
                self.edit = Resolve;
                let at = self.postponed.map_or(last, |(at, _)| at) % 8;
                self.answer = 1 + tr.breakdown().map_or(at, |b| b.arrival(tr, at));
                tr.keys = 1 << (self.answer - 1);
            }
            Role::Recall if m.offset == 0 => {
                self.edit = Return;
                tr.keys = self.mask;
                tr.bass = self.low_line;
            }
            Role::Crest if m.offset == 0 && self.mask.count_ones() > 1 => {
                self.edit = Variation;
                tr.keys = self.mask;
            }
            _ => return,
        }
        tr.written = tr.keys;
        form.response = None;
        form.rest = false;
        form.low_only = tr.keys == 0;
    }
    // Let a weak note already in the bass line finish the call. Never
    // transpose the first pulse, or invent a leading tone in a new chord.
    pub fn ground(&mut self, tr: &Track, chord: Chord) {
        use super::arrangement::Line;
        if self.mask == 0
            || self.edit != Edit::Free
            || tr.line() != Line::Rhythm
            || tr.moment.at < 2
            || tr.moment.role == Role::Mix
            || tr.reduced()
            || tr.deep_turn().is_some()
        {
            return;
        }
        let i = tr.age as usize % 4;
        // One answer per sentence is enough. Further bars keep the
        // bassist's own line, even if they also have no upper attacks.
        if tr.phrase[..i].contains(&Line::Rhythm) || tr.moment.role == Role::Suspend {
            return;
        }
        let allowed = tr.bass & !tr.bass.isolate_lowest_one() & 0x6ec0;
        let mut head = self.mask;
        while let Some(from) = head.checked_ilog2() {
            head ^= 1 << from;
            let played = self.score[from as usize].top();
            let pitch = in_register(played, (chord.bass - 4).max(29));
            if pitch == chord.bass || !chord.contains(pitch) || pitch.abs_diff(chord.bass) > 7 {
                continue;
            }
            if let Some(at) = (6u8..=14)
                .filter(|s| allowed & (1 << s) != 0 && gap(tr.bass, *s) >= 2)
                .min_by_key(|s| s.abs_diff(from as u8))
            {
                self.foundation = Some((at, from as u8, pitch));
                // Reduce a longer motif to its first, inside and final
                // attacks. Only quote the turn if both intervals survive
                // in the bass register. The bass never invents an onset.
                let first = self.mask.trailing_zeros();
                let root = self.score[first as usize].top();
                let middle = self.mask & ((1 << from) - 1) & !(1 << first);
                if let Some(pos) = middle.checked_ilog2()
                    && (root - chord.bass).rem_euclid(12) == 0
                    && let Some(before) =
                        (tr.bass & ((1 << at) - 1) & !tr.bass.isolate_lowest_one()).checked_ilog2()
                {
                    let turn = self.score[pos as usize].top();
                    let note = chord.bass + turn - root;
                    if (29..=47).contains(&note)
                        && chord.contains(note)
                        && (played - turn).signum() == (pitch - note).signum()
                        && (1..=5).contains(&pitch.abs_diff(note))
                        && (1..=5).contains(&chord.bass.abs_diff(note))
                        && at as u32 >= before + 2
                        && !before.is_multiple_of(4)
                    {
                        self.middle = Some((before as u8, pos as u8, note));
                    }
                }
                break;
            }
        }
    }
    pub fn origin(&self) -> u8 {
        self.origin
    }
    pub fn bass(&self, c: Chord) -> i32 {
        let goal = self.postponed.map_or_else(
            || self.score[15 - self.mask.leading_zeros() as usize].top(),
            |(_, p)| i32::from(p),
        );
        let tone = in_register(goal, 31);
        if c.contains(tone) && (tone - c.bass).abs() <= 9 {
            tone
        } else {
            c.support
        }
    }
    pub fn play(&self, tr: Track, c: Chord, s: u8, quarter: f32, swing: f32) -> Option<Keyboard> {
        use Edit::*;
        if matches!(self.edit, Free | Write) {
            return None;
        }
        let original = if self.edit == Resolve {
            15 - self.mask.leading_zeros() as usize
        } else {
            s as usize
        };
        let e = self.score[original];
        let ending = self.postponed.filter(|_| self.edit == Resolve);
        let old = ending.map_or_else(|| e.top(), |(_, p)| i32::from(p));
        debug_assert!(old > 0);
        let shifted = self.edit == Variation && original == 15 - self.mask.leading_zeros() as usize;
        let goal = if shifted && old <= 71 {
            old + 3
        } else if shifted {
            old - 3
        } else {
            old
        };
        let width = if self.postponed.is_some() && matches!(self.edit, Question | Resolve) {
            e.units.max(16)
        } else if self.edit == Resolve {
            e.units.max(8)
        } else {
            e.units
        };
        let units = fit(width, gap(tr.keys, s) * 2);
        let art = if self.edit == Resolve {
            Art::Resolution
        } else if units <= 2 {
            Art::Short
        } else {
            Art::Line
        };
        let gate = Value::new(units, art).play(
            s,
            quarter,
            swing,
            if self.edit == Resolve { 0.95 } else { 0.98 },
        );
        let top = if tr.style == Style::Minimal { 70 } else { 78 };
        let mut rank =
            Rank::search(Rule::Recall, 47..=top, goal, old).select(c, Default::default(), |p| {
                4 * (p - goal).abs() + (p - old).abs()
            });
        if let Some((pos, p)) = ending {
            rank.borrowed = f32::from(pos + 17);
            rank.original = f32::from(p);
        }
        let make = |pitch, pan, amount| Strike {
            mark: gate.note,
            pitch,
            level: e.force * amount,
            velocity: e.velocity,
            seconds: gate.seconds,
            colour: 0.29 + 0.4 * tr.shape,
            pan,
        };
        let lead = rank.note();
        let mut key = Keyboard::single(
            tr.keyboard(),
            make(
                lead,
                if tr.style == Style::Minimal {
                    tr.solo_pan()
                } else {
                    tr.sway + 0.12
                },
                if self.edit == Question { 0.82 } else { 1. },
            ),
        )
        .with_choice(rank);
        // Revoice inner notes downward. Never double a re-harmonized
        // note or place a neighbour a semitone below the remembered top.
        let mut ceiling = lead;
        let mut count = 1;
        for p in e
            .pitches
            .into_iter()
            .rev()
            .filter(|p| *p > 0 && (*p as i32) < old)
        {
            if self.edit == Resolve || count == 3 {
                break;
            }
            let available = (48..=ceiling - 3).filter(|n| {
                c.contains(*n)
                    && key
                        .notes
                        .iter()
                        .flatten()
                        .all(|prev| crate::harmony::distance(prev.pitch, *n) >= 2)
            });
            if let Some(next) = available.min_by_key(|n| (n - p as i32).abs()) {
                key.notes[count] = Some(make(next, if count == 1 { -0.39 } else { 0.36 }, 1.08));
                ceiling = next;
                count += 1;
            }
        }
        Some(key)
    }
}
