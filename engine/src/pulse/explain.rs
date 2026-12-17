//! Keep the intermediate masks from each writer. In a blend each lane
//! reports the program of the deck which actually owns that lane.
use super::Pulse;
use crate::{instruments::club::ClubStep, trace::Slot};

impl Pulse {
    pub(crate) fn describe(&self, step: u8, played: &ClubStep, out: &mut Slot) {
        let bass = self.primary();
        let keys = self.upper();
        let figure = if self.incoming_figure() {
            self.next.unwrap()
        } else {
            self.current
        };
        let p = self.plan;
        let s = self.sequence;
        if step == 0 && self.next.is_none() {
            for i in 0..4 {
                out.passage(i, self.current.harmonic_pair(i), 2);
            }
        }
        out.movement(step, &self.current.map, self.current.moment);
        out.theme(
            step,
            self.refrain.source,
            self.refrain.edit as u8,
            self.refrain.melody(),
        );
        let h = &mut out.h;
        h.comping = self.colour.at as f32;
        h.grip_lead = self.colour.lead as f32;
        h.omitted = self.refrain.omitted as f32;
        if let Some((at, pitch)) = self.refrain.postponed {
            h.postponed_step = f32::from(at + 1);
            h.postponed_pitch = f32::from(pitch);
        }
        h.answer_at = self.refrain.answer as f32;
        h.low_echo = self.refrain.low as f32;
        h.wait_from = self.refrain.origin() as f32;
        h.reply_kind = if s.figure == 0 { 5. } else { 2. };
        s.reply.describe(h);
        if s.reply.source > 0 && step == s.reply.target {
            let head = self.manual.heard(step);
            head.describe(h, head.left);
        }
        h.tie_step = f32::from(s.tie);
        h.tie_from = f32::from(s.held);
        if s.held != 0 {
            h.tie_pitch = keys.subject.sung[0] as f32;
        }
        keys.direction().record(h);
        h.mode = 2.;
        if self.cold && self.bar <= 4 && self.next.is_none() {
            h.entrance = 1. + self.entrance as u8 as f32;
            h.first_kick = 1. + self.first_kick as f32;
        }
        h.key = self.current.key as f32;
        h.new_key = self.next.map_or(0., |t| t.key as f32);
        h.age = self.current.age as f32;
        h.section = keys.material(keys.age) as f32;
        h.phrase = (keys.age % 8) as f32;
        h.cycle = self.bar as f32;
        h.style = self.current.style as u8 as f32;
        h.next_style = self.next.map_or(0., |t| t.style as u8 as f32 + 1.);
        h.upcoming = p.style(self.index + 1) as u8 as f32;
        h.blend = p.blend as f32;
        h.span = self.next.unwrap_or(self.current).span(p) as f32;
        h.overlap = self.next.map_or(0., |t| (t.age + 1) as f32);
        h.cue = self.cue_at.saturating_sub(self.bar) as f32;
        h.junction = self.transition as u8 as f32;
        h.owners = (self.handoff() >> 8) as f32;
        h.harmony_at = self.transition.harmony(p.blend) as f32;
        h.bass_at = self.transition.swap(p.blend) as f32;
        h.figure_at = self.transition.figure(p.blend) as f32;
        h.deck_low = bass.style as u8 as f32;
        h.deck_high = keys.style as u8 as f32;
        h.deck_figure = figure.style as u8 as f32;
        h.age_low = bass.age as f32;
        h.age_high = keys.age as f32;
        h.age_figure = figure.age as f32;
        h.kit = bass.kit() as f32;
        h.kick_note = bass.kick_note() as f32;
        h.first_patch = keys.timbre(keys.first_voice()) as u8 as f32;
        h.low_patch = bass.low_sound() as u8 as f32;
        h.main_patch = keys.keyboard() as u8 as f32;
        h.reply_patch = figure.shadow() as u8 as f32;
        h.subject = 1. + keys.subject.method as u8 as f32;
        h.intent = 1. + keys.subject.intent(&keys) as f32;
        h.motif = keys.program.motif as f32;
        h.rhythm = bass.program.rhythm as f32;
        if !bass.development.extended() && self.next.is_none() && bass.style == super::Style::House
        {
            h.house_feel = 1. + bass.house_feel() as u8 as f32;
            h.breakdown = bass.breakdown().map_or(0., |b| b as u8 as f32 + 1.);
        }
        if !bass.development.extended() && self.next.is_none() && bass.deep_turn().is_some() {
            h.breakdown = 5. + bass.subject.method as u8 as f32;
        }
        h.tone = keys.program.tone as f32;
        h.form = keys.program.form as f32;
        h.low_program = bass.program.form as f32;
        h.low_cell = bass.cell_masks[0] as f32;
        h.low_phrase = bass.phrase_masks[0] as f32;
        h.low_seq = bass.sequence_masks[0] as f32;
        h.low_form = if self.next.is_some() {
            h.low_seq
        } else {
            self.form_masks[0] as f32
        };
        h.bass = s.bass as f32;
        h.bass_pickups = (bass.bass_pickups & s.bass) as f32;
        h.keys_rest = (self.form.rest && s.harmony == 0) as u8 as f32;
        [h.plan_a, h.plan_b, h.plan_c, h.plan_d] = keys.phrase.map(|line| line as u8 as f32);
        h.return_touch = self.return_weight(step);
        h.bass_damping = self.bass_damping();
        h.palm = played.beats.palm as u8 as f32;
        h.keys_cell = keys.cell_masks[1] as f32;
        h.keys_phrase = keys.phrase_masks[1] as f32;
        h.keys_seq = keys.sequence_masks[1] as f32;
        h.keys_form = self.form_masks[1] as f32;
        h.harmony = s.harmony as f32;
        h.figure_cell = s.raw as f32;
        h.figure_free = s.free as f32;
        h.figure_limit = s.limit as f32;
        h.occupied_figure = s.blocked as f32;
        h.figure = s.figure as f32;
        h.drums = s.kick as f32;
        h.backbeat = s.clap as f32;
        h.hats = s.hats as f32;
        h.open_req = s.wanted as f32;
        h.open = s.open as f32;
        h.skins_cell = s.skins_raw as f32;
        h.shaker_cell = s.shake_raw as f32;
        h.echo_accents = s.echo_accents as f32;
        h.skins = s.skins as f32;
        h.shaker = s.shaker as f32;
        h.sparse = s.relax as u8 as f32;
        h.accent = s.accents() as f32;
        h.intensity = self.form.strength;
        if let Some(answer) = self.form.response {
            h.response = (answer.at + 1) as f32;
            h.reply = (answer.source + 1) as f32;
            h.turn = answer.turn.unwrap_or(0) as f32;
        }
        h.pivot = self.origin as f32;
        h.gate = self.form.gate;
        h.filter = self.form.filter;
        h.sweep = played.sweep.clamp(0.05, 1.);
        h.echo = self.echo;
        h.low_only = self.form.low_only as u8 as f32;
        if let Some(a) = self.accent {
            h.sync_row = if a.hand == super::phrasing::Hand::High {
                5.
            } else {
                4.
            };
            h.sync_at = (a.at + 1) as f32;
            h.sync_beat = (a.beat + 1) as f32;
            h.sync_next = if a.resolve < 16 {
                (a.resolve + 1) as f32
            } else {
                0.
            };
            h.sync_shift = a.moved as u8 as f32;
        }
        h.history = self.history as f32;
        h.record_id = self
            .openings
            .track
            .saturating_sub(u32::from(self.next.is_some() && !self.incoming_harmony()))
            as f32;
        if self.history != 0 {
            h.repeated_id = self.openings.repeated as f32;
        }
        h.cross = self.cross;
        h.soften = self.arrival_softness();
        h.heat = self.house;
        h.bass_rule = played.bass.as_ref().map_or(0., |b| b.rule as f32);
        for (at, source, _) in [self.refrain.middle, self.refrain.foundation]
            .into_iter()
            .flatten()
        {
            if step == at {
                h.bass_from = f32::from(source + 1);
            }
        }
        if h.bass_rule == 18. {
            h.join_from = f32::from(s.join_from);
            h.join_pitch = self.manual.at(s.join_from - 1).unwrap().top().pitch as f32;
        }
        if h.bass_rule == 11. {
            h.arrival = self.arrival().expect("planned root") as f32;
        }
        h.ordinal = 1. + (keys.written & ((1 << step) - 1)).count_ones() as f32;
        h.queue_mix = self.request.is_some() as u8 as f32;
        out.inversion = match s.accent {
            Some((at, grip)) if at == step => grip,
            _ => self.inversion,
        };
        if self.lines.write {
            self.describe_development(out, step);
        }
        if let Some(keys) = played.keys {
            out.choices[0] = keys.ranks[0].on(5);
        }
        if let Some(hand) = played.figure {
            out.choices[1] = hand.ranks[0].on(6);
            out.choices[2] = hand.ranks[1].on(6);
        }
    }
}
