//! A longer record still belongs to the same two decks. The decision tree
//! commits four bars, the harmony and bass fix a register, then the second
//! hand can hear the first. The player consumes the ordinary ClubStep.
mod bow;
mod chart;
mod melody;
mod pedal;
mod rhythm;

use super::{Form, Mix, Playlist, Pulse, Style, Track, arrangement::Line, sequence::Sequence};
use crate::{
    development::{Development, Ground},
    direction::Action,
    instruments::{Strike, club::Keyboard},
    lane::Lane,
    movement::{Moment, Role},
};

/// The conductor writes this for every bar before the record starts.
/// A fully scored bar owns its rhythm section, both hands and rests.
/// During a handover the two records use the common bridge instead.
#[derive(Clone, Copy)]
pub(super) enum Bar {
    Hands([u16; 2]),
    Pedal(crate::development::pedal::PedalBar),
}

impl Default for Bar {
    fn default() -> Self {
        Self::Hands([0; 2])
    }
}

impl Bar {
    pub(super) fn parts(self) -> [u16; 2] {
        match self {
            Self::Hands(masks) => masks,
            Self::Pedal(score) => score.parts,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Lines {
    pub other: Lane<Keyboard>,
    pub low: [Option<(Strike, u8)>; 16],
    bass_room: [crate::harmony::Spacing; 32],
    pub(super) sounding_bass: [i32; 32],
    pub write: bool,
    pub echo: f32,
    pub bow: bow::Bow,
    inversions: [crate::trace::Voicing; 16],
    previous: [i32; 3],
    source: [[u8; 16]; 2],
    source_bar: u8,
    figure_bar: u8,
    remembered: [u8; 16],
    returns: [(u8, f32); 3],
}

impl Lines {
    fn recall_at(&self, now: Moment) -> Option<u8> {
        if now.role == Role::Recall && now.offset < 2 && self.source_bar != 0 {
            Some(self.source_bar - 1 + now.offset)
        } else {
            None
        }
    }

    fn reserve_bass(&mut self, swing: f32, beat: f32) {
        self.sounding_bass.copy_within(16.., 0);
        self.sounding_bass[16..].fill(0);
        self.bass_room.copy_within(16.., 0);
        self.bass_room[16..].fill(Default::default());
        // The held bass can span two complete bars. A carried voice is
        // released at the next actual attack, including a manual cue.
        for (i, low) in self.low.iter().enumerate() {
            if let Some((n, _)) = low {
                let remaining = self.low[i + 1..]
                    .iter()
                    .position(Option::is_some)
                    .map_or(32, |x| i + x + 1);
                let mut end = i + 1;
                while end < remaining
                    && crate::rhythm::span(i as u8, (end - i) as u8 * 2, beat, swing)
                        < n.seconds + 0.018
                {
                    end += 1;
                }
                self.sounding_bass[i..end].fill(n.pitch);
                self.sounding_bass[end..remaining].fill(0);
                for slot in &mut self.bass_room[i..end] {
                    *slot = Default::default();
                    slot.bass(n.pitch);
                }
                self.bass_room[end..remaining].fill(Default::default());
            }
        }
    }
    pub(super) fn bass_window(&self, at: u8, duration: usize) -> crate::harmony::Spacing {
        let a = usize::from(at);
        let mut room = crate::harmony::Spacing::default();
        for &slot in &self.bass_room[a..(a + duration).min(32)] {
            room.union(slot);
        }
        room
    }
}

impl Track {
    pub(super) fn opening(self, seed: u32) -> super::Entrance {
        use super::Entrance::*;
        let d = self.development;
        let entry = match d.ground {
            Ground::Cell => return super::Entrance::new(seed),
            Ground::Figure => [Echo, Hands],
            Ground::Pedal => [Step, Clave],
            Ground::Changes => [Wide, Lift],
        };
        entry[(d.pattern % 2) as usize]
    }
    pub(super) fn span(self, plan: Playlist) -> u32 {
        if self.development.extended() {
            self.development.span
        } else {
            plan.bars
        }
    }
    pub(super) fn extend(&mut self, ground: Ground, entry: u32, blend: u32, tempo: u8) {
        self.development.tempo = tempo;
        if ground == Ground::Cell {
            return;
        }
        (self.development, self.map) = ground.plan(
            self.key,
            self.phase.to_bits(),
            entry as u8,
            blend as u8,
            tempo,
        );
        self.moment = self.map.at(0);
        self.swing = match ground {
            Ground::Changes => 0.011 + 0.006 * f32::from(self.program.rhythm % 4),
            _ => 0.004 * f32::from(self.program.rhythm % 4),
        };
        if ground != Ground::Changes {
            self.low %= 3;
        }
    }
    pub(super) fn next_ground(self, past: Development) -> Ground {
        use Ground::*;
        // Keep the same clock on both decks. At a fast tempo the gaps of
        // half-time can also carry an eighth-note pattern over the pulse.
        let even = self.program.form.is_multiple_of(2);
        match (self.style, past.ground) {
            (_, Pedal) if past.tempo > 138 => Figure,
            (_, _) if past.tempo > 138 => Pedal,
            (Style::Minimal | Style::Dub, Figure) => Pedal,
            (Style::House | Style::Deep, Changes) => Figure,
            (Style::Minimal | Style::Dub, _) if even => Figure,
            (Style::House | Style::Deep, _) => Changes,
            (_, Pedal) => Figure,
            _ => Pedal,
        }
    }
    fn subject_entry(self, role: Role) -> bool {
        match self.development.ground {
            Ground::Figure => role == Role::Crest,
            Ground::Pedal => role == Role::Response,
            Ground::Changes => role == Role::Rise,
            Ground::Cell => false,
        }
    }
    pub(super) fn sentence(self, m: Moment, action: Action) -> [Line; 4] {
        use Line::{Hold as H, Reply as A, Rhythm as R, Statement as S};
        let alternate = (m.offset / 4 + self.development.pattern) % 2 == 1;
        let rest = match self.development.ground {
            Ground::Figure => m.role == Role::Theme,
            Ground::Pedal => m.role == Role::Theme,
            Ground::Changes => m.role == Role::Close && m.offset >= 8,
            Ground::Cell => unreachable!(),
        };
        if rest
            || self.development.ground != Ground::Pedal && m.role == Role::Suspend && m.left <= 4
        {
            return [R; 4];
        }
        if m.offset == 0 && self.subject_entry(m.role) {
            return [S, H, A, R];
        }
        if m.offset.is_multiple_of(8) && matches!(m.role, Role::Crest | Role::Recall) {
            return [S, H, A, R];
        }
        match action {
            Action::Space
                if self.development.ground == Ground::Changes
                    && matches!(m.role, Role::Crest | Role::Rise | Role::Recall) =>
            {
                if alternate {
                    [H, R, A, R]
                } else {
                    [H, A, R, R]
                }
            }
            Action::Space if m.offset > 0 => {
                if alternate {
                    [R, R, H, R]
                } else {
                    [H, R, R, R]
                }
            }
            Action::Lift => {
                if alternate {
                    [S, A, R, A]
                } else {
                    [S, H, A, H]
                }
            }
            Action::Answer if m.offset > 0 => [A, R, H, A],
            Action::Return | Action::State => [S, H, A, R],
            _ if alternate => [R, S, A, R],
            _ => [S, R, A, H],
        }
    }
}

impl Pulse {
    pub(super) fn other(&self) -> Track {
        if self.incoming_figure() {
            self.next.unwrap()
        } else {
            self.current
        }
    }
    pub(super) fn develop(&mut self, m: Mix) {
        let front = self.upper();
        let low = self.primary();
        let figure = self.other();
        let blending = self.next.is_some();
        if !blending && front.moment.at == 0 {
            // A tap can arrive after the handover. Preserve its source
            // while clearing the melodic memory of the outgoing record.
            self.lines = Lines {
                returns: self.lines.returns,
                ..Default::default()
            };
            self.manual = Default::default();
        }
        self.bar += 1;
        self.accent = None;
        self.history = 0;
        self.support = None;
        self.sequence = Sequence::default();
        let level = front.moment.pressure;
        self.form = Form {
            filter: 0.41 * (level - 0.45),
            strength: front.direction().dynamics() * (0.74 + 0.28 * level),
            gate: 0.88 + 0.09 * level,
            ..Form::OPEN
        };
        self.send = if blending && self.transition == super::Transition::Echo {
            3.45
        } else {
            0.96 + 0.72 * (1. - level)
        };
        self.echo = self.send;
        self.lines.write = true;

        self.lines.echo = 0.;
        self.write_rhythm(low, m);
        self.lines.reserve_bass(self.swing, 60. / m.bpm.max(38.));
        self.write_melody(front, figure, m);
        if self.next.is_some() || front.development.ground != Ground::Pedal {
            self.lines.bow = Default::default();
        }
        let s = &self.sequence;
        self.form_masks = [s.bass, s.harmony];
        self.form.rest = s.harmony == 0;
        self.form.low_only = self.form.rest && s.figure == 0;
        if !blending {
            self.current.written = s.harmony;
            self.current.bass = s.bass;
            self.current.keys = s.harmony;
            self.current.cell_masks = [s.bass, s.harmony];
            self.current.phrase_masks = self.current.cell_masks;
            self.current.sequence_masks = self.current.cell_masks;
        }
        // Remember what the listener actually heard, after the masks,
        // quantisation and reservations. Never store an incoming preview.
        if !blending && s.figure != 0 && self.lines.figure_bar == 0 {
            self.lines.figure_bar = front.moment.at + 1;
        }
        if !blending && front.subject_entry(front.moment.role) && front.moment.offset < 2 {
            if front.moment.offset == 0 {
                self.lines.source_bar = front.moment.at + 1;
            }
            self.lines.source[front.moment.offset as usize] =
                std::array::from_fn(|i| self.manual.at(i as u8).map_or(0, |k| k.top().pitch as u8));
        }
    }

    /// Pulse sends only the upper contact of a backbeat into the hall.
    /// Sustain and spill in an existing room remain continuous.
    pub(crate) fn back_wall(&self) -> f32 {
        if !self.lines.write
            || self.next.is_some()
            || self.current.development.ground != Ground::Pedal
        {
            return 0.;
        }
        let m = self.current.moment;
        let open = match m.role {
            Role::Theme => m.left == 1,
            Role::Response => m.offset % 8 == 3 || m.offset % 8 == 5,
            Role::Rise | Role::Crest | Role::Recall => m.offset % 4 == 3,
            Role::Suspend => m.offset.is_multiple_of(2),
            _ => false,
        };
        if open { 1. } else { 0.17 }
    }
    pub(crate) fn repeats(&self) -> f32 {
        if self.lines.write {
            self.lines.echo
        } else {
            0.
        }
    }
    // Three previous *actual attacks* explain the tap in musical time.
    // This is a trace of the score, not a fabricated strike or a meter.
    pub(crate) fn ear(&mut self, slot: &mut crate::trace::Slot, part: Option<Keyboard>, step: u8) {
        let (pitch, gain) = self.lines.returns[0];
        if pitch > 0 {
            slot.h.figure_return = gain;
            slot.h.figure_origin = f32::from((step + 13) % 16 + 1);
            slot.h.figure_pitch = f32::from(pitch);
        }
        self.lines.returns.rotate_left(1);
        self.lines.returns[2] = if self.lines.echo > 0. {
            part.map_or((0, 0.), |group| (group.top().pitch as u8, self.lines.echo))
        } else {
            (0, 0.)
        };
    }
    pub(super) fn describe_development(&self, out: &mut crate::trace::Slot, step: u8) {
        use super::refrain::Edit;
        let tr = self.upper();
        let now = tr.moment;
        let half = if (now.role == Role::Recall || tr.subject_entry(now.role)) && now.offset == 1 {
            1
        } else {
            0
        };
        let source = if self.lines.source_bar == 0 || self.next.is_some() {
            0
        } else {
            self.lines.source_bar + half
        };
        let at = self.current.moment.at + 1;
        let edit = if self.next.is_some() || source == 0 {
            Edit::Free
        } else if at == source {
            Edit::Write
        } else if now.role == Role::Recall && now.offset < 2 {
            Edit::Return
        } else if self.sequence.harmony != 0 {
            Edit::Variation
        } else {
            Edit::Free
        };
        out.theme(step, source, edit as u8, self.lines.source[half as usize]);
        out.inversion = self.lines.inversions[step as usize];
        let h = &mut out.h;
        h.bow = self.lines.bow.at as f32;
        if self.lines.bow.at == 1 << step {
            out.inversion = self.lines.bow.grip;
        }
        h.subject = 0.;
        h.intent = 0.;
        if self.next.is_none() {
            [h.plan_a, h.plan_b, h.plan_c, h.plan_d] = tr.outline();
        }
        h.ground = tr.development.ground as u8 as f32;
        h.ground_low = self.primary().development.ground as u8 as f32;
        h.ground_other = self.other().development.ground as u8 as f32;
        h.figure_delay = self.lines.echo;
        h.figure_home = self.lines.figure_bar as f32;
        h.variation_at = tr.development.pattern as f32;
        if self.next.is_none()
            && let Bar::Pedal(plan) = tr.parts[tr.age as usize % 4]
        {
            h.joined_notes = f32::from(plan.ties & self.sequence.harmony);
            h.phrasing = f32::from(plan.phrasing());
        }
        h.solo_patch = if (self.other().development.ground == Ground::Changes
            || self.sequence.harmony == 0)
            && self.sequence.figure != 0
        {
            self.other().shadow() as u8 as f32
        } else if self.sequence.harmony != 0 {
            tr.keyboard() as u8 as f32
        } else {
            0.
        };
        h.answer_bar = self.lines.remembered[step as usize] as f32;
        h.reply_kind = 0.;
        h.return_touch = 0.;

        if let Some(note) = self
            .manual
            .at(step)
            .map(|k| k.top())
            .filter(|n| n.mark.across > 0)
        {
            h.sync_at = 1. + f32::from(step);
            h.sync_row = 5.;
            h.sync_beat = f32::from(note.mark.across);
            let n = self.manual.next(step).0;
            if n < 16 {
                h.sync_next = 1. + f32::from(n);
            }
        }
    }
}

#[cfg(test)]
mod tests;
