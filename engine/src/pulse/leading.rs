//! Restrict motion with both endpoints already known. Replace a weak
//! event, never insert an extra note, change its gate, move an accent or
//! assume the next phrase will start on a particular chord.
use super::{Pulse, Track, refrain::Edit};
use crate::{decision::Rule, instruments::club::Keyboard, movement::Role, trace::Rank};
impl Pulse {
    pub(super) fn connect(
        &self,
        tr: Track,
        step: u8,
        key: &mut Keyboard,
        next: Option<Keyboard>,
    ) -> bool {
        if step.is_multiple_of(4)
            || self.next.is_some()
            || self.refrain.edit != Edit::Free
            || tr.moment.at < 4
            || !matches!(
                tr.moment.role,
                Role::Theme
                    | Role::Rise
                    | Role::Response
                    | Role::Crest
                    | Role::Close
                    | Role::Recall
            )
            || self
                .form
                .response
                .is_some_and(|r| step == r.source || step == r.at)
            || self
                .accent
                .is_some_and(|v| v.at == step || v.resolve == step)
            || ![Rule::Cell, Rule::Answer]
                .iter()
                .any(|&k| key.ranks[0].kind == k as u8 as f32)
        {
            return false;
        }
        let last = self.manual.attacks;
        let Some(previous) = last.checked_ilog2().and_then(|i| self.manual.at(i as u8)) else {
            return false;
        };
        let Some(after) = next else {
            return false;
        };
        // A broken chord can leave its only note in the highest slot.
        let top = |k: Keyboard| k.notes.into_iter().flatten().map(|s| s.pitch).max();
        let (Some(from), Some(to)) = (top(previous), top(after)) else {
            return false;
        };
        let mut tones = key.notes.iter_mut().flatten();
        let Some(note) = tones.next() else {
            return false;
        };
        if tones.next().is_some() || !(3..=4).contains(&from.abs_diff(to)) || note.mark.units > 12 {
            return false;
        }
        let range = from.min(to) + 1..=from.max(to) - 1;
        let price = |n: i32| 3 * (n - from).abs().max((n - to).abs()) + (to - n).abs();
        let decision = Rank::search(Rule::Passing, range, to, from).select(
            self.chord,
            Default::default(),
            price,
        );
        if decision.count == 0. {
            return false;
        }
        let p = decision.note();
        if (p - to).abs() > 2 || (p - from).abs() > 2 {
            return false;
        }
        note.pitch = p;
        note.velocity *= 0.87;
        note.level *= 0.90;
        key.ranks[0] = decision;
        true
    }
    pub(super) fn arrival(&self) -> Option<i32> {
        let tr = self.current;
        let pair = (tr.age % 8 / 2) as usize;
        if self.next.is_some()
            || tr.age.is_multiple_of(2)
            || pair >= 3
            || self.bar >= self.cue_at
            || tr.moment.at < 4
            || self.form.low_only
            || self.refrain.edit != Edit::Free
            || matches!(tr.moment.role, Role::Space | Role::Suspend | Role::Recall)
        {
            return None;
        }
        let bass = tr.harmonic_pair(pair + 1).bass;
        (bass != self.chord.bass).then_some(bass)
    }
    pub(super) fn pickup(&self, step: u8) -> Option<i32> {
        if step < 13
            || self.sequence.bass >> step != 1
            || self.sequence.bass.count_ones() < 2
            || self
                .accent
                .is_some_and(|a| a.at == step || a.resolve == step)
            || self.sequence.harmony & (1 << step) != 0
        {
            return None;
        }
        let target = self.arrival()?;
        let old = self.chord.bass;
        let direction = (old - target).signum();
        [1, 2, -1, -2]
            .into_iter()
            .map(|i| target + i * direction)
            .find(|&n| {
                (29..=43).contains(&n) && n != old && (n - old).abs() <= 9 && self.chord.contains(n)
            })
    }
}
