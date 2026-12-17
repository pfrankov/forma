//! Write one inside voice into a held melody. The three deck handoffs
//! change the players independently, but there is only one sentence.
use super::{Method, Pulse, Style, Track, refrain::Edit};
use crate::{
    ensemble::{Inside, Place},
    instruments::{Strike, club::Keyboard},
};

impl Pulse {
    fn allows_support(&self, tr: Track) -> bool {
        use crate::movement::Role;
        if self.manual.attacks == 0
            || tr.age == 0
            || self.refrain.origin() != 0
            || matches!(
                self.refrain.edit,
                Edit::Question | Edit::Resolve | Edit::Return
            )
            || matches!(tr.moment.role, Role::Suspend | Role::Space)
            || tr.deep_turn().is_some()
        {
            return false;
        }
        if tr.mechanical() {
            return tr.moment.at >= 4
                && tr.moment.offset == 0
                && matches!(tr.moment.role, Role::Crest | Role::Rise | Role::Recall);
        }
        let pos = tr.subject.intent(&tr);
        match tr.subject.method {
            Method::Riff => matches!(pos, 1 | 3 | 5 | 6),
            Method::Arch | Method::Pedal => matches!(pos, 1 | 2 | 4 | 5 | 6),
            Method::Period => matches!(pos, 1 | 2 | 3 | 5 | 6),
        }
    }

    pub(super) fn score_support(&mut self, share: f32) {
        self.inside_voice(share);
        self.colour_accent();
    }
    fn inside_voice(&mut self, share: f32) {
        self.support = None;
        let tr = self.upper();
        if !self.allows_support(tr) {
            return;
        }
        self.sequence.limit = 1;
        let player = if self.incoming_figure() {
            self.next.unwrap()
        } else {
            self.current
        };
        let bass = self.sequence.bass;
        let result = self
            .manual
            .accompany(self.chord, player.reply_pitch, [0; 3], |head, at| {
                if self.form.response.is_some_and(|r| r.at == head.at) {
                    return None;
                }
                // A single answering finger has no chord to rake across.
                let margin = 0.024;
                let down = head.across == at + 1;
                let pulse = bass & (1 << at) != 0;
                if head.left - margin < self.manual.beat * 0.25
                    || (!down && !pulse && !at.is_multiple_of(2))
                {
                    return None;
                }
                self.sequence.raw |= 1 << at;
                let index = (bass & ((2u16 << at) - 1)).checked_ilog2()?;
                let cost = if down {
                    0
                } else if pulse {
                    12
                } else if at.is_multiple_of(4) {
                    19
                } else {
                    24
                };
                Some(Place {
                    low: self.low_line[index as usize].pitch,
                    low_at: index as u8 + 1,
                    cost,
                    margin,
                })
            });
        self.sequence.free = result.free;
        self.sequence.blocked = result.blocked;
        let Some(Inside {
            link,
            rank,
            mark,
            seconds,
            ..
        }) = result.best
        else {
            return;
        };
        let from = link.source - 1;
        let key = self.touch(from, tr, self.manual.at(from).unwrap()).top();
        let scale = match tr.style {
            Style::Minimal => 0.32,
            Style::Dub => 0.24,
            Style::Deep => 0.36,
            Style::House => 0.29,
        };
        let note = Strike {
            pitch: rank.note(),
            level: key.level * scale * (0.53 + 0.47 * share),
            mark,
            seconds,
            velocity: key.velocity * 0.77,
            colour: key.colour * 0.81,
            pan: key.pan * 0.54 + 0.09 * tr.sway,
        };
        let hand = if self.incoming_figure() {
            self.next.as_mut().unwrap()
        } else {
            &mut self.current
        };
        hand.reply_pitch = note.pitch;
        self.sequence.reply = link;
        self.sequence.figure = 1 << link.target;
        self.support = Some(Keyboard::single(player.shadow(), note).with_choice(rank));
    }

    // One harmonic accent in the written gesture. Wait for the reply before
    // assigning spare fingers, so a new chord can never steal its note.
    fn colour_accent(&mut self) {
        use crate::{harmony::Spacing, movement::Role};
        let tr = self.current;
        if self.next.is_some()
            || self.manual.attacks == 0
            || matches!(self.refrain.edit, Edit::Question | Edit::Resolve)
            || matches!(tr.moment.role, Role::Suspend | Role::Space)
            || tr.deep_turn().is_some()
        {
            return;
        }
        let prior = tr.grip;
        let mut choice = None;
        let mut weight = (0, 0);
        let mut attacks = self.manual.attacks;
        while attacks != 0 {
            let s = attacks.trailing_zeros() as u8;
            attacks &= attacks - 1;
            let hand = self.manual.at(s).unwrap();
            let top = hand.top();
            let fingers = hand.notes.iter().flatten().count();
            if fingers == 3 {
                let mut held = hand.notes.map(|n| n.unwrap().pitch);
                held.sort_unstable();
                self.current.grip = held;
                return;
            }
            if self.sequence.tie == s + 1
                || top.mark.units < 6
                || self
                    .form
                    .response
                    .is_some_and(|r| r.at == s || r.source == s)
                || hand.ranks[0].kind == crate::decision::Rule::Passing as u8 as f32
            {
                continue;
            }
            let first = self.manual.attacks.trailing_zeros() == u32::from(s);
            // Leave the short second stroke bare. Dub already has a pair
            // of held keys. Broaden only its call, never each echo.
            if !first && tr.style != Style::Minimal {
                continue;
            }
            if tr.style == Style::Minimal && tr.age % 2 == 1 && tr.moment.pressure < 0.68 {
                continue;
            }
            let mut room = Spacing::default();
            if let Some(reply) = self.support {
                room.reserve(reply.top().pitch);
                room = room.across_octaves();
            }
            // This theme is read from the uppermost note on every recall.
            for n in top.pitch + 1..=73 {
                room.exclude(n);
            }
            // The bass can change under a held chord. Respect its whole
            // path, even if the first pulse enters after the keyboard.
            let start = (self.sequence.bass & ((2u32 << s) - 1) as u16)
                .checked_ilog2()
                .unwrap_or(u32::from(s)) as usize;
            let end = (s as usize + usize::from(top.mark.units).div_ceil(2)).min(16);
            let mut bass = 0;
            for n in &self.low_line[start..end] {
                if n.pitch != 0 {
                    room.bass(n.pitch);
                    if bass == 0 {
                        bass = n.pitch;
                    }
                }
            }
            let grip = self.chord.around(top.pitch, prior, room, bass, 3);
            let size = 1 + usize::from(grip.mid > 0.) + usize::from(grip.low > 0.);
            let strength = (size, top.mark.units);
            if size > fingers && strength > weight {
                choice = Some((s, grip));
                weight = strength;
            }
        }
        if let Some((s, grip)) = choice {
            self.current.grip = [grip.low, grip.mid, grip.high].map(|n| n as i32);
            self.sequence.accent = Some((s, grip));
        }
    }
}
