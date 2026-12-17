//! A continuous two-deck score on one clock. During a segue both records
//! use the same harmony and share the kick. The low end has a single owner.
use crate::{
    harmony::{Chord, in_register},
    score::Mix,
    synth::Random,
};
mod arrangement;
mod bass;
mod colour;
mod continuation;
mod deep;
mod development;
mod dialogue;
mod drums;
mod entrance;
use entrance::Entrance;
mod explain;
mod form;
pub(crate) mod groove;
mod house;
mod idiom;
mod leading;
mod minimal;
mod motif;
mod opening;
mod phrasing;
mod program;
mod refrain;
mod sequence;
mod step;
mod subject;
pub(crate) use subject::Method;
mod track;
use form::Form;
use program::{Memory, Transition};
use track::Track;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Minimal,
    Dub,
    Deep,
    House,
}

mod palette;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playlist {
    pub bars: u32,
    pub blend: u32,
    pub count: u32,
    pub route: u32,
}
impl Playlist {
    fn movement(
        self,
        p: program::Program,
        entry: u32,
        prior: Option<&crate::movement::Movement>,
    ) -> crate::movement::Movement {
        let voice = p.form.wrapping_mul(5) ^ p.motif ^ p.rhythm.rotate_left(1);
        let build = |choice| crate::movement::Movement::pulse(self.bars, self.blend, entry, choice);
        let proposed = build(voice);
        // A neighbouring track may reuse a colour, but it should not
        // reach all its arrivals and exits in exactly the same order.
        if prior.is_some_and(|m| m.same_form(&proposed)) {
            build(voice ^ 1)
        } else {
            proposed
        }
    }
    pub fn from_controls(v: &[f32]) -> Self {
        Self {
            bars: (v[0] as u32).clamp(32, 128),
            blend: (v[1] as u32).clamp(4, 16),
            count: (v[2] as u32).clamp(1, 8),
            route: v[3] as u32,
        }
    }
    fn start(self, seed: u32) -> u32 {
        if self.route & (1 << 16) != 0 {
            ((seed >> 4) + 1) % self.count
        } else {
            0
        }
    }
    // One tempo per set. Authored files keep their exact pace and span.
    // Each lane couples a clock to a way of developing the first record.
    fn transport(self, seed: u32) -> (i8, crate::development::Ground) {
        use crate::development::Ground::*;
        if self.route & (1 << 16) == 0 {
            return (0, Cell);
        }
        let lane = seed as usize & 3;
        (match self.style(self.start(seed)) {
            Style::Minimal => [(0, Cell), (24, Pedal), (4, Cell), (6, Cell)],
            Style::Dub => [(21, Pedal), (-11, Figure), (-8, Figure), (-9, Cell)],
            Style::Deep => [(-8, Cell), (-11, Figure), (-12, Cell), (-6, Cell)],
            Style::House => [(-3, Changes), (0, Changes), (-2, Cell), (1, Changes)],
        })[lane]
    }
    pub fn pace(self, seed: u32) -> f32 {
        self.transport(seed).0 as f32
    }
    fn style(self, i: u32) -> Style {
        [Style::Minimal, Style::Dub, Style::Deep, Style::House]
            [((self.route >> (2 * (i % self.count))) & 3) as usize]
    }
}

#[derive(Clone)]
pub struct Pulse {
    composer: Random,
    performance: u32,
    entrance: Entrance,
    cold: bool,
    first_kick: u16,
    current: Track,
    arrangement: arrangement::Arrangement,
    lines: development::Lines,
    colour: colour::Colour,
    memory: Memory,
    palette: palette::Palette,
    openings: opening::Openings,
    transition: Transition,
    pub form: Form,
    refrain: refrain::Refrain,
    sequence: sequence::Sequence,
    accent: Option<phrasing::Accent>,
    // Time since the last upper release, in sixteenths at the barline.
    quiet_steps: f32,
    manual: crate::lane::Lane<crate::instruments::club::Keyboard>,
    low_line: [bass::BassNote; 16],
    support: Option<crate::instruments::club::Keyboard>,
    next: Option<Track>,
    index: u32,
    plan: Playlist,
    request: Option<u32>,
    pub chord: Chord,
    notes: [i32; 3],
    inversion: crate::trace::Voicing,
    form_masks: [u16; 2],
    history: u8,
    origin: u8,
    pub house: f32,
    pub swing: f32,
    pub echo: f32,
    send: f32,
    pub cross: f32,
    bar: u32,
    cue_at: u32,
}
impl Pulse {
    pub fn new(seed: u32, key: i32, plan: Playlist) -> Self {
        let mut composer = Random::new(seed ^ 0x41a12ce);
        let mut memory = Memory::default();
        let program = memory.next(&mut composer);
        let mut palette = palette::Palette::default();
        let index = plan.start(seed);
        let mut first = Track::new(
            plan.style(index),
            key,
            &mut composer,
            program,
            plan.movement(program, 0, None),
        );
        let (bias, ground) = plan.transport(seed);
        first.extend(ground, 0, plan.blend, (126 + bias as i32) as u8);
        let current = palette.cast(first);
        Self {
            current,
            lines: Default::default(),
            colour: Default::default(),
            arrangement: Default::default(),
            composer,
            memory,
            palette,
            openings: opening::Openings::default(),
            transition: Transition::Glide,
            form: Form::OPEN,
            refrain: Default::default(),
            sequence: sequence::Sequence::default(),
            accent: None,
            quiet_steps: 0.,
            manual: Default::default(),
            low_line: Default::default(),
            support: None,
            performance: seed ^ 0x571678af,
            plan,
            next: None,
            request: None,
            entrance: current.opening(seed),
            cold: true,
            first_kick: u16::from(current.first_beat()) * 16,
            index,
            bar: 0,
            cue_at: current.span(plan) - plan.blend,
            notes: [53, 59, 67],
            inversion: Default::default(),
            form_masks: [0; 2],
            history: 0,
            origin: 0,
            house: current.heat,
            swing: current.swing,
            chord: current.harmonic(),
            cross: 0.,
            echo: 0.,
            send: 0.,
        }
    }
    pub(crate) fn signature(&self) -> u32 {
        let tr = self.current;
        crate::launch::pack([
            // The two high bits of the style nibble describe the
            // independent accompaniment. Old scores have zero here.
            tr.style as u8 | ((tr.development.ground as u8) << 2),
            self.entrance as u8,
            // Compact the four stable instrument ID ranges for local history.
            match tr.keyboard() as u8 {
                x @ 48..=49 => x - 48 + 4,
                x @ 52..=55 => x - 52,
                x @ 10..=13 => x - 10,
                x @ 27..=30 => x - 27 + 4,
                x @ 36..=39 => x - 36 + 8,
                x => x - 43 + 12,
            },
            tr.low_sound() as u8 - 31,
            (self.chord.bass % 12) as u8,
            tr.kit(),
            tr.program.rhythm,
            tr.program.motif,
        ])
    }
    pub fn join_session(&mut self) {
        self.cold = false;
    }
    pub fn vary(&mut self, seed: u32) {
        self.request = Some(seed);
    }
    pub fn contour(&self) -> crate::expression::Contour {
        let now = self.current.moment.club();
        if let Some(next) = self.next {
            now.mix(next.moment.club(), self.cross)
        } else {
            now
        }
    }
    pub fn cues(&self) -> crate::mix::Cues {
        let sweep = if self.next.is_some() && self.transition == Transition::Filter {
            1. - (2. * self.cross - 1.).abs()
        } else {
            0.
        };
        crate::mix::Cues {
            light: (self.upper().shape + 0.54 * (self.contour().light - 0.5)).clamp(0.05, 0.95),
            focus: if self.upper().style == Style::Dub {
                1.
            } else {
                0.
            },
            sweep,
            ..Default::default()
        }
    }
    pub fn bar_number(&self) -> u32 {
        self.bar
    }

    pub fn grid(&self, row: u32) -> u16 {
        let s = &self.sequence;
        match row {
            0 => s.kick,
            1 => s.clap,
            2 => s.hats,
            3 => s.open,
            4 => s.shaker | s.skins,
            5 => s.bass,
            6 => s.harmony,
            7 => s.figure,
            8 => {
                self.colour.at
                    | if self.lines.write {
                        self.lines.bow.at
                    } else {
                        0
                    }
            }
            _ => 0,
        }
    }
    pub fn incoming_age(&self) -> Option<u32> {
        self.next.map(|track| track.age)
    }
    pub fn handoff(&self) -> u32 {
        (u32::from(self.cross >= 0.5) << 8)
            | (u32::from(self.incoming_harmony()) << 9)
            | (u32::from(self.incoming_figure()) << 10)
    }
    fn primary(&self) -> Track {
        match self.next {
            Some(b) if self.cross >= 0.5 => b,
            _ => self.current,
        }
    }
    fn incoming_harmony(&self) -> bool {
        self.next
            .is_some_and(|b| b.age >= self.transition.harmony(self.plan.blend))
    }
    fn incoming_figure(&self) -> bool {
        self.next
            .is_some_and(|b| b.age >= self.transition.figure(self.plan.blend))
    }
    fn upper(&self) -> Track {
        if self.incoming_harmony() {
            self.next.unwrap()
        } else {
            self.current
        }
    }
    pub fn grounds(&self) -> u32 {
        self.primary().development.ground as u32
            | ((self.upper().development.ground as u32) << 2)
            | ((self.other().development.ground as u32) << 4)
    }
    pub(crate) fn materials(&self) -> [crate::material::Material; 2] {
        let first = self.current.material;
        [
            first,
            self.next.as_ref().map_or(first, |track| track.material),
        ]
    }

    pub fn title(&self) -> u32 {
        self.current.style as u32 + (self.next.map_or(0, |x| x.style as u32 + 1) << 4)
    }
    fn cue(&mut self, plan: Playlist) {
        let requested = self.request.is_some();
        if let Some(seed) = self.request.take() {
            self.composer = Random::new(seed);
        }
        self.index = if self.plan != plan {
            0
        } else {
            (self.index + 1) % plan.count
        };
        self.plan = plan;
        // The tonic may stay in place, or move one step round the circle.
        // The next transition starts a full record after this cue.
        self.current.map.transition(self.current.age, plan.blend);
        let key = in_register(self.current.key + self.composer.choose(&[0, 5, -5]), 33);
        self.openings.cue();
        self.transition = self.memory.transition(&mut self.composer);
        let program = self.memory.next(&mut self.composer);
        let mut incoming = Track::new(
            plan.style(self.index),
            key,
            &mut self.composer,
            program,
            plan.movement(program, plan.blend, Some(&self.current.map)),
        );
        let past = self.current.development;
        incoming.development.tempo = past.tempo;
        // In a compact set, leave one full turn and its first reprise
        // intact. Then give a record room to expand. A long set can
        // return to short cuts at a boundary, never halfway through a song.
        let age = self.openings.track;
        let continue_long = past.extended() && (past.tempo > 138 || !age.is_multiple_of(4));
        let expand = !past.extended()
            && (requested
                || age > plan.count + 1 && (age.is_multiple_of(3) || program.form % 2 == 1));
        if plan.route & (1 << 16) != 0 && (continue_long || expand) {
            incoming.extend(
                incoming.next_ground(past),
                plan.blend,
                plan.blend,
                past.tempo,
            );
        }
        self.cue_at = self.bar + incoming.span(plan);
        incoming.subject.contrast(self.current.subject);
        self.next = Some(self.palette.cast(incoming));
    }
    pub fn start_bar(&mut self, m: Mix, plan: Playlist) {
        if self.bar > 0 {
            self.current.age += 1;
            if let Some(track) = &mut self.next {
                track.age += 1;
                if track.age == self.plan.blend {
                    self.current = *track;
                    self.refrain = Default::default();
                    self.next = None;
                }
            }
        }
        if self.next.is_none()
            && (self.bar >= self.cue_at || self.request.is_some() || self.plan != plan)
        {
            self.cue(plan);
        }
        self.conduct(m);
        self.current.arrange(m.variety, self.next.is_some());
        if self.current.age == 0 {
            self.current.material = self.arrangement.material(self.current, 0);
        }
        let a = self.current;
        if let Some(b) = &mut self.next {
            b.arrange(m.variety, true);
            if b.age == 0 {
                b.material = self.arrangement.material(*b, self.plan.blend);
            }
            let t = self.transition.phase(b.age, self.plan.blend);
            self.cross = t * t * (3. - 2. * t);
            // The kit, bass and two keyboard lines run on a common
            // clock. Only the bass changes at the low frequency handoff.
            if b.age < self.transition.harmony(self.plan.blend) {
                b.keys = 0;
            } else {
                self.current.keys = 0;
            }
            if t < 0.5 {
                b.bass = 0;
            } else {
                self.current.bass = 0;
            }
            self.house = a.heat + (b.heat - a.heat) * self.cross;
            self.swing = a.swing + (b.swing - a.swing) * self.cross;
        } else {
            self.cross = 0.;
            self.house = a.heat;
            self.swing = a.swing;
        }
        (self.chord, self.origin) = match self.next {
            None => (a.harmonic(), 0),
            // Even the shortest late blend must land on the new tonic.
            Some(b) if b.age == self.transition.swap(self.plan.blend) => (b.chord(5), 3),
            Some(b) => match (self.transition.phase(b.age, self.plan.blend) * 4.) as u8 {
                0 => (a.harmonic(), 1),
                // Neighbouring keys share IV of the lower key with I of
                // the upper. Its tones lead into the new minor ninth.
                1 => (
                    match (b.key - a.key).rem_euclid(12) {
                        5 => a.chord(3),
                        7 => a.chord(0),
                        _ => a.chord(5),
                    },
                    2,
                ),
                2 => (b.chord(5), 3),
                _ => (b.harmonic(), 4),
            },
        };
        let b = self.next.unwrap_or(a);
        let incoming = self.incoming_harmony();
        let front = self.upper();
        self.lines.write = false;
        self.lines.echo = 0.;
        if a.development.extended() || b.development.extended() {
            self.develop(m);
            self.write_colour();
            return;
        }
        (self.notes, self.inversion) = track::voice(
            self.chord,
            self.notes,
            match front.style {
                Style::Minimal => false,
                Style::Dub => front.age % 16 < 8,
                Style::Deep => true,
                Style::House => front.age % 8 >= 4,
            },
        );
        let blending = self.next.is_some();
        // A hand can enter several bars before the low-frequency swap.
        // Give each hand a short envelope around its own handoff. Neither
        // its tone nor the gate length should depend on bass ownership.
        let share = |cut: u32| {
            self.next.map_or(1., |n| {
                let reach = (self.plan.blend / 4) as f32;
                let away = ((n.age as f32 + 0.5 - cut as f32).abs() / reach).min(1.);
                0.56 + 0.44 * away * away * (3. - 2. * away)
            })
        };
        let harmony_weight = share(self.transition.harmony(self.plan.blend));
        let figure_weight = share(self.transition.figure(self.plan.blend));
        let playing = if incoming {
            self.next.as_mut().unwrap()
        } else {
            &mut self.current
        };
        self.form = Form::write(playing, blending, harmony_weight);
        let opening = self.cold && !blending && self.bar < 4;
        if opening {
            self.entrance.write(playing, &mut self.form);
            if self.bar == 0
                && matches!(playing.style, Style::Dub | Style::Deep)
                && (playing.bass | playing.keys) & 1 == 0
            {
                if playing.style == Style::Dub {
                    playing.keys = (playing.keys & !0xf) | 1;
                    playing.written = playing.keys;
                    self.form.response = None;
                } else {
                    playing.bass = (playing.bass & !0x0f) | 1;
                }
            }
        }
        playing.line().phrase(playing, &mut self.form);
        self.form_masks = [playing.bass, self.form.attacks(playing)];
        self.refrain.intervention(playing, &mut self.form, blending);
        let held = self.sequence.tie;
        if held != 0 && !incoming {
            // A cue may have replaced the upcoming hold by a passage.
            // Keep the ringing finger while its player still owns the bar.
            playing.keys = 0;
            self.form.response = None;
            self.form.rest = false;
            self.form.low_only = false;
        }
        self.history = if !blending {
            self.openings
                .follow(playing, &mut self.form, m.variety, &self.refrain)
        } else {
            0
        };
        if self.history > 0 && self.refrain.edit == refrain::Edit::Restate {
            self.refrain.edit = refrain::Edit::Free;
        }
        if !blending {
            self.refrain.ground(playing, self.chord);
        }
        self.accent = if self.refrain.edit == refrain::Edit::Free {
            phrasing::Accent::choose(
                playing,
                self.form,
                blending,
                self.openings.past_opening() && self.history == 0 && !self.refrain.completing,
            )
        } else {
            None
        };
        let send = |tr: Track| match tr.style {
            Style::Dub => 2.34 + 2.06 * tr.shape,
            Style::Minimal => 1.92 + 0.97 * tr.shape,
            Style::Deep => 1.32 + 0.34 * (1. - tr.moment.pressure),
            Style::House => 1.23 + 0.24 * tr.moment.pressure,
        };
        self.send = (send(a) * (1. - self.cross) + send(b) * self.cross)
            * (0.84 + 0.32 * a.moment.club().far);
        if blending {
            let intensity = 1. - (2. * self.cross - 1.).abs();
            match self.transition {
                Transition::Echo => {
                    self.send += 3.65 * intensity;
                    self.form.gate *= 1. - 0.46 * intensity;
                    if !incoming && intensity > 0.57 {
                        // Leave one pitched fragment to the delay line.
                        playing.keys &= playing.keys.wrapping_neg();
                    }
                }
                Transition::Filter => {
                    self.form.filter -= 0.50 * intensity;
                    self.form.gate *= 1. + 0.63 * intensity;
                }
                Transition::Percussion if intensity > 0.56 => {
                    playing.keys &= playing.keys.wrapping_neg();
                    self.form.strength *= 1. - 0.57 * intensity;
                    self.form.gate *= 0.78;
                }
                _ => {}
            }
        }
        let intro_bar = self.bar;
        self.bar += 1;
        self.sequence = sequence::Sequence {
            harmony: self.form.attacks(&self.upper()),
            bass: self.primary().bass,
            held: if incoming { 0 } else { held },
            motif: if blending {
                Default::default()
            } else {
                self.refrain.motif
            },
            ..Default::default()
        };
        self.score_bass();
        self.score_harmony(m);
        self.join_bass();
        self.score_support(figure_weight);
        self.sequence.percussion(self.primary(), blending);
        if opening {
            self.entrance.drums(&mut self.sequence, intro_bar);
            if intro_bar == 0 {
                self.first_kick =
                    u16::from(self.entrance.first_kick(&self.sequence, self.current.style));
            }
            let wait = self.first_kick.saturating_sub(16 * intro_bar as u16);
            if wait >= 16 {
                self.sequence.kick = 0;
            } else if wait > 0 || intro_bar * 16 == self.first_kick as u32 {
                self.sequence.kick = (self.sequence.kick & (0xffff << wait)) | (1 << wait);
            }
        }
        self.sequence.fit_drums(self.primary(), m.energy);
        self.write_colour();
        if !blending {
            self.refrain.remember(self.current, &self.manual);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod ensemble_tests;
