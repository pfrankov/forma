//! The data behind the inspector. Both destinations consume the exact same
//! score commands. Forecasts advance only a private, bounded copy of Score.
//! The wire consists solely of repr(C) f32 records. Describe its columns
//! from those declarations so the browser never has a parallel layout.
use crate::{
    harmony::Chord,
    instruments::{Ensemble, Events, Strike, club::ClubStep},
    score::{Mix, Score},
    stage::Part,
    synth::{Frame, Note, Wave},
};
macro_rules! columns {
    ($name:ident, $($field:ident),+ $(,)?)=>{
        #[repr(C)]
        #[derive(Clone,Copy,Debug,Default,PartialEq)]
        pub struct $name {$(pub $field:f32,)+}
        impl $name { const FIELDS:&'static str=stringify!($($field),+); }
    };
}

columns!(
    Header,
    mode,
    bar,
    step,
    offset,
    seed_low,
    seed_high,
    bpm,
    swing,
    light,
    energy,
    space,
    depth,
    ticks,
    group,
    enabled,
    requested,
    queued,
    root,
    guide,
    fifth,
    colour,
    chord,
    key,
    new_key,
    phrase,
    section,
    age,
    cycle,
    queue_mix,
    style,
    next_style,
    upcoming,
    blend,
    span,
    cue,
    overlap,
    junction,
    owners,
    harmony_at,
    bass_at,
    figure_at,
    deck_low,
    deck_high,
    deck_figure,
    age_low,
    age_high,
    age_figure,
    kit,
    motif,
    rhythm,
    tone,
    form,
    low_program,
    ground,
    ground_low,
    ground_other,
    variation_at,
    joined_notes,
    phrasing,
    bow,
    comping,
    grip_lead,
    figure_home,
    figure_delay,
    figure_return,
    figure_origin,
    figure_pitch,
    solo_patch,
    answer_bar,
    low_cell,
    low_phrase,
    low_seq,
    bass_pickups,
    keys_rest,
    plan_a,
    plan_b,
    plan_c,
    plan_d,
    bass_from,
    join_from,
    join_pitch,
    bass_damping,
    return_touch,
    palm,
    low_form,
    bass,
    keys_cell,
    keys_phrase,
    keys_seq,
    keys_form,
    harmony,
    figure_cell,
    figure_free,
    figure_limit,
    occupied_figure,
    gesture,
    reverse,
    figure,
    drums,
    backbeat,
    hats,
    open_req,
    aperture,
    open,
    skins_cell,
    shaker_cell,
    echo_accents,
    skins,
    shaker,
    sparse,
    accent,
    intensity,
    response,
    reply,
    turn,
    pivot,
    gate,
    filter,
    sweep,
    echo,
    low_only,
    ordinal,
    intro,
    backing_rule,
    line_at,
    line_pitch,
    line_prior,
    line_seconds,
    line_share,
    line_motion,
    transposed,
    next_root,
    lead,
    companion,
    sustain,
    lift,
    history,
    record_id,
    repeated_id,
    cross,
    heat,
    bass_rule,
    lead_rule,
    events,
    voices,
    rejected,
    actual,
    target,
    glide,
    solo,
    dry,
    hall_body,
    hall_air,
    manual,
    width,
    trim,
    master_cut,
    elapsed,
    variation,
    peak_frames,
    bridge_at,
    bridge_1,
    bridge_2,
    bridge_3,
    bridge_4,
    held_a,
    held_b,
    held_c,
    ripple,
    pedal,
    path_place,
    path_action,
    path_last,
    path_older,
    path_before,
    path_energy,
    path_variety,
    path_blocked,
    path_draw,
    path_still,
    path_late,
    path_theme,
    path_answer,
    path_lift,
    path_space,
    path_return,
    first_patch,
    low_patch,
    main_patch,
    reply_patch,
    kick_note,
    sync_row,
    sync_at,
    sync_beat,
    sync_next,
    sync_shift,
    preroll,
    movement_at,
    opening_level,
    segment,
    pressure,
    home_bar,
    edit,
    omitted,
    postponed_step,
    postponed_pitch,
    answer_at,
    wait_from,
    reply_kind,
    reply_from,
    reply_target,
    reply_key,
    reply_low_at,
    reply_low,
    reply_next,
    tie_step,
    tie_from,
    tie_pitch,
    low_echo,
    shade,
    perspective,
    depth_now,
    shade_now,
    held_from,
    held_to,
    held_at,
    arrival,
    entrance,
    first_kick,
    house_feel,
    breakdown,
    soften,
    legato_from,
    wind_from,
    subject,
    intent,
    habitat,
    wildlife,
    air_level,
    damped,
    tie_a,
    tie_b,
    tie_c,
    lead_voice,
    bass_voice,
    chord_voice,
    reply_voice,
    kick_voice,
);
columns!(
    Event, row, bus, instrument, note, level, velocity, seconds, pan, tone, rise, delay, role,
    units, art, across, fall, placement, voice, family, edge, point, brightness, rise_shape, ring
);
columns!(
    Source,
    row,
    note,
    index,
    model,
    center,
    rate,
    level,
    pan,
    delay,
    attack,
    gate,
    release,
    hz,
    range,
    drive,
    close,
    q,
    band,
    trim,
    available,
    read_from,
    relax,
    bloom,
    bend,
    exciter_mix,
    exciter_model,
    pickup_frames,
    pickup_amount,
    even_response,
    odd_response,
    pickup_hz,
    pickup_gain,
    contact_point,
    contact_force,
    contact_edge,
    sounding
);
columns!(
    Rank, row, kind, pitch, goal, previous, prior, count, price, other, cost, third, cost3,
    excluded, blocks, block_cost, low, high, weight, repeat, original, interval, remaining,
    landing, borrowed, hold
);
columns!(
    Voicing, prev_low, prev_mid, prev_high, low, mid, high, cost, low2, mid2, high2, cost2, count,
    top, ninth, protected
);
columns!(
    Channel,
    level,
    distance,
    pan,
    cut,
    roll,
    bell,
    direct,
    early,
    late,
    delay,
    low,
    high,
    crossed,
    drum_room,
    contact_send,
    wall_focus,
    wall_low
);
columns!(Harmony, root, chord, span);
columns!(Section, role, end, level);
columns!(Theme, pitch);
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Slot {
    pub h: Header,
    pub notes: [Event; 14],
    pub layers: [Source; 24],
    pub choices: [Rank; 3],
    pub channels: [Channel; 9],
    pub inversion: Voicing,
    pub sequence: [Harmony; 8],
    pub map: [Section; crate::movement::CAPACITY],
    pub motif_line: [Theme; 16],
    pub peaks: [Frame; 13],
}
impl Slot {
    pub fn movement(
        &mut self,
        step: u8,
        map: &crate::movement::Movement,
        m: crate::movement::Moment,
    ) {
        self.h.movement_at = m.at as f32;
        self.h.opening_level = map.initial as f32;
        self.h.segment = m.index as f32;
        self.h.pressure = m.pressure;
        if step == 0 {
            for (slot, data) in self.map.iter_mut().zip(&map.sections[..map.used as usize]) {
                *slot = Section {
                    role: data.role as u8 as f32,
                    end: data.end as f32,
                    level: data.level as f32,
                };
            }
        }
    }
    pub fn theme(&mut self, step: u8, bar: u8, edit: u8, line: [u8; 16]) {
        self.h.home_bar = bar as f32;
        self.h.edit = edit as f32;
        if step == 0 {
            self.motif_line = line.map(|v| Theme { pitch: v as f32 });
        }
    }
    pub fn passage(&mut self, i: usize, c: Chord, bars: u8) {
        self.sequence[i] = Harmony {
            root: c.bass as f32,
            chord: c.mask as f32,
            span: bars as f32,
        };
    }
    pub fn window(&mut self, window: Option<crate::arpeggio::Window>) {
        if let Some(w) = window {
            self.h.gesture = w.shape as u8 as f32 + 1.;
            self.h.reverse = w.reverse as u8 as f32;
        }
    }
    pub fn chord(&mut self, c: Chord) {
        let h = &mut self.h;
        h.root = c.bass as f32;
        h.guide = c.guide as f32;
        h.fifth = c.support as f32;
        h.colour = c.color as f32;
        h.chord = c.mask as f32;
    }
    pub fn register(&mut self, cast: crate::timbre::Cast) {
        for n in &mut self.notes[..self.h.events as usize] {
            let voice = cast.voice(n.row as u8);
            let colour = voice.physical();
            n.voice = voice.id();
            n.family = colour.family as f32;
            n.edge = colour.edge;
            n.point = colour.point;
            n.brightness = colour.brightness;
            n.rise_shape = colour.rise;
            n.ring = colour.ring;
        }
    }
    pub fn push(&mut self, n: Event) {
        let i = self.h.events as usize;
        debug_assert!(i < self.notes.len());
        if let Some(to) = self.notes.get_mut(i) {
            *to = n;
            self.h.events += 1.;
        }
    }
    pub fn note(&mut self, row: u8, bus: Part, code: u8, n: Strike) {
        self.push(Event {
            row: row as f32,
            bus: bus as u8 as f32,
            instrument: code as f32,
            note: n.pitch as f32,
            level: n.level,
            velocity: n.velocity,
            seconds: n.seconds,
            units: n.mark.units as f32,
            art: n.mark.art as u8 as f32,
            across: n.mark.across as f32,
            pan: n.pan,
            tone: n.colour,
            ..Default::default()
        });
    }
    pub fn drum(&mut self, row: u8, code: u8, gain: f32) {
        self.push(Event {
            row: row as f32,
            bus: Part::Kit as u8 as f32,
            instrument: code as f32,
            level: gain,
            ..Default::default()
        });
    }
    pub fn source(
        &mut self,
        row: u8,
        pitch: i32,
        event: crate::sampler::Event,
        pickup: crate::sampler::Pickup,
    ) {
        let i = self.h.voices as usize;
        debug_assert!(i < self.layers.len());
        if let Some(s) = self.layers.get_mut(i) {
            *s = Source {
                bend: event.env.bend,
                exciter_mix: event.env.blend,
                exciter_model: if event.env.blend > 0. {
                    event.env.carrier as u8 as f32
                } else {
                    0.
                },
                pickup_frames: pickup.offset as f32,
                pickup_amount: pickup.amount,
                even_response: pickup.even,
                odd_response: pickup.odd,
                pickup_hz: pickup.focus,
                pickup_gain: pickup.emphasis,
                contact_point: event.zone.contact.point,
                contact_force: event.zone.contact.force,
                contact_edge: event.zone.contact.edge,
                sounding: event.pitch as f32,
                row: row as f32,
                note: pitch as f32,
                close: event.env.close,
                relax: event.env.relax,
                bloom: event.env.bloom(),
                q: event.env.resonance,
                band: event.env.band,
                trim: event.zone.gain,
                available: event.available(),
                read_from: event.zone.skipped(),
                index: if event.zone.model == crate::oscillator::Model::Recording {
                    event.zone.index as f32
                } else {
                    -1.
                },
                model: event.zone.model as u8 as f32,
                center: event.zone.center,
                rate: event.ratio,
                level: event.level,
                pan: event.pan,
                delay: event.delay,
                attack: event.env.attack,
                gate: event.env.gate,
                release: event.env.release,
                hz: event.env.low,
                range: event.env.high,
                drive: event.env.drive,
            };
            self.h.voices += 1.;
        }
    }
}
// Live slots are stamped at the actual frame. The projected clock samples
// the same control envelopes at sub-step resolution, including a changing
// tempo. It never claims sample positions or meter readings in the future.
pub struct Forecast {
    sound: crate::Tone,
    pub target: crate::Tone,
    elapsed: f64,
    since: f64,
    quantum: f64,
}
impl Forecast {
    pub fn new(
        sound: crate::Tone,
        target: crate::Tone,
        elapsed: f64,
        since: f64,
        rate: f32,
    ) -> Self {
        Self {
            sound,
            target,
            elapsed,
            since,
            quantum: crate::BLOCK as f64 / rate as f64,
        }
    }
    pub fn next(&mut self, ticks: f64, slot: &mut Slot) -> Mix {
        for _ in 0..4 {
            // Integrate the tempo glide over a quarter step. A held
            // callback uses its end tempo, half a quantum ahead of the
            // continuous curve. Three bounded corrections to the duration
            // suffice even at the steepest supported tempo changes.
            let pace = self.sound.mix.bpm.max(1.) as f64;
            let area = ticks.max(0.) * 3.75;
            let mut dt = area / pace;
            let target = self.target.at(self.since + 0.5 * dt);
            let diff = target.mix.bpm as f64 - pace;
            if diff.abs() > 0.0001 {
                let tau = crate::Tone::GLIDE as f64;
                for _ in 0..3 {
                    // Mean progress of 1-exp(-t/tau) in this interval.
                    let x = dt / tau;
                    let integral = x * (0.5 - x * (1. / 6. - x * (1. / 24. - x / 120.)));
                    let progress = integral + (1. - integral) * 0.5 * self.quantum / tau;
                    dt = area / (pace + diff * progress);
                }
            }
            self.since += dt;
            self.elapsed += dt;
            self.sound.glide(target, dt as f32);
        }
        self.sound.mix.settled = self.target.at(self.since).mix.settled;
        slot.h.target = self.target.mix.mode() as f32;
        slot.h.elapsed = self.elapsed as f32;
        slot.h.glide = self.since as f32;
        self.sound.mix
    }
}
pub struct Recorder {
    pub rows: Box<[Slot]>,
    pub pos: usize,
    pub ready: bool,
    pub watching: bool,
    pub bridge: (f64, [i32; 4]),
    complete: bool,
    frames: u32,
    peaks: [Frame; 13],
}
impl Recorder {
    pub fn new() -> Self {
        Self {
            rows: vec![Slot::default(); 48].into_boxed_slice(),
            pos: 0,
            ready: false,
            watching: false,
            bridge: (0., [0; 4]),
            complete: false,
            frames: 0,
            peaks: [[0.; 2]; 13],
        }
    }
    pub fn watch(&mut self, on: bool) {
        if self.watching != on {
            self.watching = on;
            self.complete = false;
        }
    }
    #[inline]
    pub fn observe(
        &mut self,
        parts: &crate::stage::Tracks,
        sends: &crate::stage::Sends,
        out: Frame,
    ) {
        if !self.watching {
            return;
        }
        self.frames += 1;
        let early = std::array::from_fn(|j| sends.walls[j] + sends.crossed[j]);
        let returns = [sends.direct, early, sends.hall, sends.repeat, out];
        for (peak, frame) in self.peaks.iter_mut().zip(parts.iter().chain(&returns)) {
            for c in 0..2 {
                peak[c] = peak[c].max(frame[c].abs());
            }
        }
    }
    pub fn begin(&mut self, step: u8, offset: usize) -> &mut Slot {
        // Keep the preceding bar available even when the inspector was
        // opened after the decision that caught the listener's attention.
        if self.ready && step == 0 {
            self.rows.copy_within(..16, 32);
        }
        self.pos = step as usize;
        self.ready = true;
        let slot = &mut self.rows[self.pos];
        *slot = Slot::default();
        slot.h.offset = offset as f32;
        slot.h.actual = 1.;
        // Window ending immediately before this attack. Never report a
        // partial first step after opening or returning from the background.
        if self.complete {
            slot.h.peak_frames = self.frames as f32;
            slot.peaks = self.peaks;
        }
        self.complete = self.watching;
        self.frames = 0;
        self.peaks = [[0.; 2]; 13];
        slot
    }
    pub fn project(&mut self, score: &Score, clock: Forecast) {
        if self.ready {
            score.project(clock, &mut self.rows[self.pos + 1..32]);
        }
    }
    pub fn count(i: usize) -> usize {
        let s = &Slot::default();
        match i {
            0 | 5 => 1,
            1 => s.notes.len(),
            2 => s.layers.len(),
            3 => s.choices.len(),
            4 => s.channels.len(),
            6 => s.sequence.len(),
            7 => s.peaks.len(),
            8 => s.map.len(),
            9 => s.motif_line.len(),
            _ => 0,
        }
    }
    pub fn field(i: usize) -> &'static str {
        match i {
            0 => Header::FIELDS,
            1 => Event::FIELDS,
            2 => Source::FIELDS,
            3 => Rank::FIELDS,
            4 => Channel::FIELDS,
            5 => Voicing::FIELDS,
            6 => Harmony::FIELDS,
            7 => crate::sampler::NAMES,
            8 => Section::FIELDS,
            9 => Theme::FIELDS,
            _ => "",
        }
    }
}
// Play into a real ensemble, or trace the same commands without starting a voice.
fn acoustic_row(part: Part, role: u8) -> u8 {
    if part == Part::Bass {
        4
    } else {
        match role {
            1 => 7,
            2 => 6,
            _ => 5,
        }
    }
}
pub struct Output<'a> {
    pub cast: crate::timbre::Cast,
    pub slot: &'a mut Slot,
    pub live: Option<(&'a mut Ensemble, &'a Wave)>,
}
impl Output<'_> {
    pub fn hold(
        &mut self,
        notes: &[Note],
        previous: [i32; 3],
        night: f32,
        amount: f32,
        texture: usize,
    ) {
        for n in notes.iter().filter(|n| !previous.contains(&n.midi)) {
            self.command(n, 1);
        }
        if let Some((e, w)) = &mut self.live {
            e.hold(
                notes,
                night,
                amount,
                texture,
                self.cast.voice(7).physical(),
                w,
            );
        }
    }
    pub fn play(&mut self, mut n: Note, role: u8) {
        let row = acoustic_row(n.colour.part(), role);
        let tone = self.cast.voice(row).physical();
        n.rise *= tone.rise_scale();
        n.fall *= 1. + 0.19 * tone.ring;
        n.tone = (n.tone + 0.23 * tone.brightness).clamp(0., 1.);
        self.command(&n, role);
        if let Some((e, w)) = &mut self.live {
            if row == 5 {
                let onset = crate::release::Onset::note(n.midi, n.delay);
                self.slot.h.damped += e.bank.make_room(onset, w.rate) as f32;
            }
            if !e.bank.play(n, w, tone) {
                self.slot.h.rejected += 1.
            }
        }
    }
    fn command(&mut self, n: &Note, role: u8) {
        let part = n.colour.part();
        let row = acoustic_row(part, role);
        self.slot.push(Event {
            row: row as f32,
            bus: part as u8 as f32,
            instrument: n.colour as u8 as f32,
            note: n.midi as f32,
            velocity: n.velocity,
            level: n.gain,
            pan: n.pan,
            rise: n.rise,
            seconds: n.gate.map_or(0., |g| g.seconds),
            units: n.gate.map_or(0., |g| g.note.units as f32),
            art: n.gate.map_or(0., |g| g.note.art as u8 as f32),
            across: n.gate.map_or(0., |g| g.note.across as f32),
            fall: n.fall,
            tone: n.tone,
            delay: n.delay,
            role: role as f32,
            ..Default::default()
        });
    }
    pub fn lift_pedal(&mut self) {
        if let Some((e, w)) = &mut self.live {
            e.bank.acoustic.lift_pedal(w);
        }
    }
    pub fn retain(&mut self, mask: u16, duration: f32) {
        if let Some((e, w)) = &mut self.live {
            e.bank.retain(mask, duration, w);
        }
    }
    pub fn release(&mut self) {
        if let Some((e, w)) = &mut self.live {
            e.release(w);
        }
    }
    pub fn cut(&mut self, mask: u16) {
        if let Some((e, w)) = &mut self.live {
            e.circuit.retain(mask, w);
        }
    }
    pub fn neon(&mut self, n: Events) {
        if let Some(v) = n.harmony {
            if v.starts_chord() {
                self.slot.note(4, Part::Bass, 19, v.bass);
            }
            for (i, t) in v.upper.into_iter().enumerate() {
                if v.attacks(i) {
                    self.slot.note(7, Part::Bow, 18, t);
                } else if v.ties[i] != 0 {
                    let h = &mut self.slot.h;
                    *[&mut h.tie_a, &mut h.tie_b, &mut h.tie_c][i] = t.pitch as f32;
                }
            }
        }
        if let Some(t) = n.melody {
            self.slot.note(5, Part::Keys, 17, t);
            self.slot.notes[self.slot.h.events as usize - 1].delay = n.delay;
        }
        if let Some((sound, t)) = n.figure {
            self.slot.note(6, Part::Pluck, 14 + sound as u8, t);
        }
        if let Some((e, w)) = &mut self.live {
            if let Some(key) = n.melody {
                self.slot.h.damped += e.make_room(key.pitch, n.delay, w.rate) as f32;
            }
            if let Some((_, key)) = n.figure {
                self.slot.h.damped += e.make_room(key.pitch, 0., w.rate) as f32;
            }
            if !e.play(n, w, self.cast) {
                self.slot.h.rejected += 1.;
            }
        }
    }
    pub fn pulse(&mut self, n: ClubStep, hands: &mut crate::circuit::Hands) {
        use crate::instruments::club::Detail;
        if let Some(v) = n.beats.kick {
            self.slot.drum(0, 21, v);
        }
        if let Some((v, _)) = n.beats.clap {
            let wood = self.slot.h.ground_low == crate::development::Ground::Figure as u8 as f32;
            self.slot.drum(1, if wood { 57 } else { 22 }, v);
        }
        if let Some((v, open)) = n.beats.hat {
            self.slot.h.aperture = n.beats.aperture;
            self.slot.drum(2, if open { 24 } else { 23 }, v);
        }
        if let Some(d) = &n.beats.detail {
            match d {
                Detail::Tap(v) => self.slot.drum(3, 25, *v),
                Detail::Pickup(v) => self.slot.drum(3, 26, *v),
            }
        }
        if let Some(b) = &n.bass {
            self.slot.note(4, Part::Bass, b.sound as u8, b.note);
        }
        for (row, bus, hand) in [(5, Part::Keys, n.keys), (6, Part::Pluck, n.figure)] {
            if let Some(hand) = hand {
                for t in hand.notes.into_iter().flatten() {
                    self.slot.note(row, bus, hand.patch as u8, t);
                }
            }
        }
        for t in n.comping.into_iter().flatten() {
            self.slot.note(
                7,
                Part::Keys,
                crate::instruments::club::Patch::Wurlitzer as u8,
                t,
            );
        }
        for t in n.bow.into_iter().flatten() {
            self.slot
                .note(7, Part::Keys, crate::instruments::club::BOW, t);
        }
        let comping_with_figure = n.comping[0].is_some() && n.keys.is_none();
        let timing = n.timing;
        self.slot.h.preroll = timing.lead;
        let live = self.live.as_mut().map(|(e, w)| (&mut e.circuit, w.rate));
        hands.step(
            n,
            &mut crate::circuit::Rack {
                cast: self.cast,
                live,
                slot: self.slot,
            },
        );
        for note in &mut self.slot.notes[..self.slot.h.events as usize] {
            let group = timing.delay[if note.row == 7. {
                if comping_with_figure { 6 } else { 5 }
            } else {
                note.row as usize
            }];
            note.placement = group - timing.lead;
            note.delay = self.slot.layers[..self.slot.h.voices as usize]
                .iter()
                .filter(|s| s.row == note.row && s.note == note.note)
                .map(|s| s.delay)
                .reduce(f32::min)
                .unwrap_or(group);
        }
    }
}
