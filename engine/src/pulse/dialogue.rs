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
                let margin = 0.024 + player.shadow().spread((head.pitch - 3).min(68));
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
}
