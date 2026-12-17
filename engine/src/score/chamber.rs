//! Space the slow voices around the played line. A second hand may
//! colour a long syllable once in a pair of bars. No second solo.
use super::{Bar, Note, Part, Random, Scene, Score};
use crate::{
    ensemble::{Place, Presence, Support},
    lane::Lane,
    movement::Role,
    trace::{Output, Voicing},
};

#[derive(Clone, Default)]
pub(super) struct Chamber {
    pub melody: Lane<Note>,
    pub presence: Presence,
    pub voicing: Voicing,
    keys: Support,
    reason: u8,
    previous: i32,
    note: Option<Note>,
}

impl Score {
    fn key_rest(&self) -> u8 {
        if self.form.melody.is_none() {
            return 0;
        }
        if self.scene == Scene::Sleep
            || self.form.sparse
            || self.moment.role == Role::Space
            || (self.count <= 2
                && self.form.intro == 0
                && self.group() & (crate::stage::flag(Part::Bass) | crate::stage::flag(Part::Bow))
                    != 0)
        {
            return 2;
        }
        if self.form.companion.is_none() && self.form.melody != Some(Part::Keys) {
            return 1;
        }
        if !self.bar.is_multiple_of(2) {
            return 3;
        }
        if self.chamber.melody.attacks == 0 {
            return 5;
        }
        7
    }
    pub(super) fn score_keys(&mut self, bar: Bar, previous_bass: i32) {
        let reason = self.key_rest();
        let c = &mut self.chamber;
        c.keys = Default::default();
        c.note = None;
        c.reason = reason;
        if self.moment.at == 0 {
            c.previous = 0;
        }
        if reason != 7 {
            return;
        }
        c.keys = c
            .melody
            .accompany(bar.chord, c.previous, self.held, |head, at| {
                // Answer a syncopation on its beat. Otherwise let the
                // finger, breath or pluck settle for at least an eighth.
                let down = head.across == at + 1;
                if !down && at - head.at < 2 {
                    return None;
                }
                let cost = if down {
                    0
                } else if at.is_multiple_of(4) {
                    3
                } else if at - head.at == 2 {
                    6
                } else {
                    11
                };
                Some(Place {
                    cost,
                    low: self.pedal,
                    low_at: u8::from(self.pedal != 0 && self.pedal != previous_bass),
                    margin: 0.062,
                })
            });
        let Some(inner) = c.keys.best else {
            c.reason = if c.keys.free == 0 { 5 } else { 6 };
            return;
        };
        let from = c.singer(inner.link.source - 1, self.scene).unwrap();
        let mut hand = Random::at(
            self.key as u32,
            self.moment.at as u32,
            inner.rank.note() as u32,
        );
        c.previous = inner.rank.note();
        c.note = Some(Note {
            gate: Some(crate::rhythm::Gate {
                note: inner.mark,
                seconds: inner.seconds,
            }),
            colour: self.form.keyboard,
            midi: c.previous,
            velocity: (from.velocity * 0.78 + 0.018 * hand.signed()).clamp(0.1, 0.58),
            // The response sits farther back than the source. Allow
            // its attack through the ringing string, with less weight
            // when both hands are at the same piano.
            gain: (from.gain
                * if from.colour.part() == Part::Keys {
                    0.78
                } else {
                    1.19
                })
            .min(0.014)
                * self.expression.chord,
            tone: from.tone * 0.73,
            pan: -from.pan * 0.72,
            delay: 0.018 + 0.014 * hand.unit(),
            rise: 0.061 + 0.19 * from.rise,
            fall: 0.92 + 0.42 * inner.seconds,
        });
    }
}

impl Chamber {
    pub(super) fn singer(&self, step: u8, scene: Scene) -> Option<Note> {
        let mut note = self.melody.at(step)?;
        if scene == Scene::Still {
            let touch = self.melody.inflection(step);
            note.velocity *= touch;
            note.gain *= (1. + touch) * 0.5;
        }
        Some(note)
    }
    pub(super) fn play(&self, step: u8, out: &mut Output) {
        let h = &mut out.slot.h;
        h.backing_rule = self.reason as f32;
        self.presence.focus.describe(h, self.presence.seconds);
        h.line_share = self.presence.fraction;
        h.figure_free = self.keys.free as f32;
        h.occupied_figure = self.keys.blocked as f32;
        if let Some(inside) = self.keys.best {
            inside.link.describe(h);
            h.figure = (1u16 << inside.link.target) as f32;
            if step == inside.link.target {
                out.slot.choices[1] = inside.rank.on(6);
                out.play(self.note.unwrap(), 2);
            } else {
                h.backing_rule = 4.;
            }
        }
    }
}
