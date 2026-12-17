//! The realtime generator. Only the constructor allocates. The worklet owns
//! one isolated WebAssembly instance, including its planar output buffer.
mod acoustic;
mod arpeggio;
mod arrangement;
mod bridge;
mod circuit;
mod decision;
mod development;
mod direction;
mod dsp;
mod ensemble;
mod expression;
mod halo;
mod harmony;
mod instruments;
mod lane;
mod launch;
mod line;
mod material;
mod meter;
mod mix;
mod movement;
mod nature;
mod neon;
mod oscillator;
mod phrase;
mod pipe;
mod preview;
mod pulse;
mod recollection;
mod release;
mod rhythm;
mod sampler;
mod score;
mod space;
mod spectra;
mod stage;
mod synth;
mod timbre;
mod trace;
use stage::{PLAYERS, Part, Position, Stage};

use acoustic::Touch;
use instruments::Ensemble;
use score::{Mix, Score};
use space::Space;
use synth::{Wave, pole};

const BLOCK: usize = 128;
const ARRANGEMENT: usize = 20 + 5 * PLAYERS;
const CONTROLS: usize = ARRANGEMENT + 6;
const GRAIN_SEND: [f32; 5] = [0.38, 0.081, 0.58, 1., 0.52];

#[derive(Clone, Copy)]
struct Tone {
    mix: Mix,
    tempo_residue: f32,
    touch: [Touch; PLAYERS],
    seat: [Position; PLAYERS],
    levels: [f32; 9],
    enabled: u8,
    habitat: f32,
    plan: pulse::Playlist,
}

impl Tone {
    fn read(values: &[f32; CONTROLS]) -> Self {
        let [
            mode,
            bpm,
            energy,
            light,
            space,
            strike,
            metal,
            sustain,
            strings,
            solids,
            rhythm,
            keys,
            veil,
            width,
            halo,
            depth,
            variety,
            drums,
            wind,
            sky,
            ..,
        ] = *values;
        let edit = |base: f32, offset: f32| base * (1. - offset.abs()) + offset.max(0.);
        let players = values[20..ARRANGEMENT].as_chunks::<5>().0;
        Self {
            enabled: values[CONTROLS - 1] as u8,
            tempo_residue: 0.,
            habitat: match values[ARRANGEMENT + 4] {
                x if mode == 0. && (-1. ..4.).contains(&x) => x,
                _ => nature::OFF,
            },
            plan: pulse::Playlist::from_controls(&values[ARRANGEMENT..]),
            mix: Mix {
                pulse: (mode == 2.) as u8 as f32,
                neon: (mode == 3.) as u8 as f32,
                still: (mode == 0.) as u8 as f32,
                sleep: (mode == 1.) as u8 as f32,
                energy,
                settled: 0.,
                light,
                space,
                depth,
                variety,
                bpm,
            },
            touch: std::array::from_fn(|i| {
                let [action, colour, ring, _, _] = players[i];
                Touch {
                    strike: edit(strike, action),
                    metal: edit(metal, colour),
                    sustain: edit(sustain, ring),
                }
            }),
            seat: std::array::from_fn(|i| Position {
                distance: players[i][3],
                balance: players[i][4],
            }),
            levels: [
                strings, solids, rhythm, keys, veil, width, halo, drums, wind,
            ],
        }
        .daylight(sky)
    }
    fn levels(&self) -> [f32; 9] {
        // The bowed bed loses the room's quiet-mode trim at the same
        // time its own fader goes to zero. Compensate the overlap once.
        let mut levels = self.levels;
        let p = self.mix.pulse;
        levels[4] *=
            1. + p * (1.52 + 2.8 * self.mix.neon + 1.04 * self.mix.still - 0.72 * self.mix.sleep);
        // A bowed note or pedal may have started minutes ago.
        // Ease it down at control rate without a new excitation.
        let hush = self.mix.sleep * self.mix.settled;
        levels[4] *= 1. - 0.33 * hush;
        levels[6] *= 1. - 0.37 * hush;
        levels[2] *= 1. - 0.22 * hush;
        levels
    }
    fn daylight(mut self, sky: f32) -> Self {
        self.mix.light = (self.mix.light + sky * 0.17).clamp(0., 1.);
        self
    }
    fn at(self, since_change: f64) -> Self {
        let mut target = self;
        let m = &mut target.mix;
        // Several minutes per arc, independent of the browser's timer cadence.
        let mins = since_change as f32 / 60.;
        let settling = 1. - (-mins / 8.).exp();
        m.settled = settling;
        let arc = (mins * 1.45).sin() * (mins * 0.78).sin();
        m.bpm -= (m.still * 3. + m.sleep * 8.) * settling;
        m.light *= 1. - settling * (m.sleep * 0.62 + m.still * 0.16);
        m.energy *= 1. + m.pulse * arc * 0.12 - (m.still * 0.17 + m.sleep * 0.56) * settling;
        target
    }
    const GLIDE: f32 = 2.6;
    fn glide(&mut self, next: Self, dt: f32) {
        let k = 1. - (-dt / Self::GLIDE).exp();
        let tone = 1. - (-dt / 0.14).exp();
        let same = (next.mix.neon - self.mix.neon).abs()
            + (next.mix.pulse - self.mix.pulse).abs()
            + (next.mix.still - self.mix.still).abs()
            + (next.mix.sleep - self.mix.sleep).abs()
            < 0.015;
        if same {
            self.mix.neon = next.mix.neon;
            self.mix.pulse = next.mix.pulse;
            self.mix.still = next.mix.still;
            self.mix.sleep = next.mix.sleep;
        }
        // Slow tempo motion often advances by a fraction of a float's
        // spacing per audio block. Carry that fraction into the next
        // update so the renderer and the larger forecast steps agree.
        let change = self.tempo_residue + (next.mix.bpm - self.mix.bpm - self.tempo_residue) * k;
        let pace = self.mix.bpm + change;
        self.tempo_residue = change - (pace - self.mix.bpm);
        let k = if same { tone } else { k };
        self.mix.blend(next.mix, k);
        self.mix.bpm = pace;
        for (now, goal) in self.touch.iter_mut().zip(next.touch) {
            now.strike += (goal.strike - now.strike) * k;
            now.metal += (goal.metal - now.metal) * k;
            now.sustain += (goal.sustain - now.sustain) * k;
        }
        for (seat, goal) in self.seat.iter_mut().zip(next.seat) {
            seat.distance += (goal.distance - seat.distance) * k;
            seat.balance += (goal.balance - seat.balance) * k;
        }
        for (a, b) in self.levels.iter_mut().zip(next.levels) {
            *a += (b - *a) * k;
        }
    }
}

struct Engine {
    wave: Wave,
    ensemble: Ensemble,
    meter: meter::Meter,
    trace: trace::Recorder,
    preview: preview::Preview,
    score: Score,
    room: Space,
    repeats: space::Repeats,
    stage: Stage,
    halo: halo::Halo,
    landscape: nature::Landscape,
    sound: Tone,
    target: Tone,
    elapsed: f64,
    since_change: f64,
    last_carry: f64,
    pace: f32,
    cutoff: f32,
    movement: f32,
    contour: expression::Contour,
    out: [f32; BLOCK * 2],
}

impl Engine {
    fn new(rate: f32, seed: u32, mut sound: Tone) -> Self {
        // A set has one transport. The first record sets its tempo bias.
        // Subsequent daylight updates keep it, authored tempos bypass it.
        let pace = sound.plan.pace(Score::opening(seed).0.next());
        sound.mix.bpm += pace;
        let wave = Wave::new(rate);
        let ensemble = Ensemble::new(seed, &wave);
        Self {
            halo: halo::Halo::new(&wave, seed),
            landscape: nature::Landscape::new(rate, seed),
            meter: meter::Meter::default(),
            trace: trace::Recorder::new(),
            preview: preview::Preview::new(&wave, seed),
            wave,
            ensemble,
            score: Score::new(seed, sound.plan),
            stage: Stage::new(rate),
            room: Space::new(rate, sound.mix.bpm),
            repeats: space::Repeats::new(rate, sound.mix.bpm),
            sound,
            target: sound,
            elapsed: 0.,
            since_change: 0.,
            last_carry: -10.,
            pace,
            cutoff: pole(3000., rate),
            movement: 0.,
            contour: Default::default(),
            out: [0.; BLOCK * 2],
        }
    }
    fn set(&mut self, mut t: Tone) {
        if t.mix.pulse > 0.5 {
            if self.target.mix.pulse < 0.5
                && let Some(bias) = self.score.arm(t.plan)
            {
                self.pace = bias;
            }
            if t.plan.route & (1 << 16) != 0 {
                t.mix.bpm += self.pace;
            }
        }
        if self.target.mix.neon == 0. && t.mix.neon > 0.5 {
            self.trace.bridge = (
                self.elapsed,
                self.score.approach_neon(self.sound.mix, &mut self.ensemble),
            );
        } else if self.target.mix.pulse > 0.5
            && t.mix.pulse == 0.
            && self.elapsed - self.last_carry > 4.0
        {
            self.trace.bridge = (
                self.elapsed,
                self.score
                    .carry(&mut self.ensemble.bank, &self.wave, self.sound.mix.pulse),
            );
            self.last_carry = self.elapsed;
        }
        if self.target.mix.still != t.mix.still
            || self.target.mix.neon != t.mix.neon
            || self.target.mix.pulse != t.mix.pulse
        {
            self.since_change = 0.;
        }
        self.target = t;
    }
    fn controls(&mut self, frames: usize) {
        let dt = frames as f32 / self.wave.rate;
        self.elapsed += dt as f64;
        self.since_change += dt as f64;
        let target = self.target.at(self.since_change);
        self.sound.glide(target, dt);
        let m = self.sound.mix;
        self.score.roster(m, self.target);
        let audible = target.levels[..5]
            .iter()
            .chain(&target.levels[7..])
            .any(|x| *x > 0.);
        let field = if self.preview.selected.is_none() && audible {
            m.still * (0.97 - 0.22 * m.settled)
        } else {
            0.
        };
        self.landscape
            .update(target.habitat, field, self.wave.rate, frames);
        if self.target.mix.pulse > 0.5 {
            self.score.plan = self.target.plan;
        }
        self.ensemble.prepare(self.sound.touch);
        self.preview.prepare(self.sound.touch, self.sound.levels);
        self.contour = self
            .contour
            .mix(self.score.contour, 1. - (-dt / 1.65).exp());
        self.stage.perspective = self.contour.far;
        self.stage.positions = self.sound.seat;
        self.stage.lead = self.score.lead();
        self.stage.electronic = m.pulse;
        self.stage.neon = m.neon;
        // Slew the send around phrase boundaries. Changing the send
        // doesn't modify echoes that are already in the room.
        self.stage.echo += (self.score.club.echo - self.stage.echo) * pole(8.2, 1. / dt);
        let back_wall = m.pulse * self.score.club.back_wall();
        self.stage.back_wall += (back_wall - self.stage.back_wall) * pole(6.3, 1. / dt);
        self.repeats.update(m.bpm);
        self.room.update(m, self.stage.echo);
        self.room
            .console
            .update(self.score.program(), self.wave.rate, frames);
        // The very first seating is set by the first played bar below.
        if self.elapsed > dt as f64 {
            self.stage
                .update(self.preview.selected, m.depth, m.space, frames, false);
        }

        self.cutoff = pole(
            (1950. + m.light * 11300. + 8150. * m.pulse + 7200. * m.neon)
                * (1. - 0.49 * m.sleep - 0.14 * m.still)
                * (1.
                    + (self.contour.light - 0.5)
                        * (0.63 * m.still + 0.51 * m.sleep + 0.17 * m.neon)),
            self.wave.rate,
        );
        let t = self.elapsed;
        self.movement = (0.72 * (0.69 * t).sin() + 0.28 * (0.324 * t).sin()) as f32;
    }
    fn record_stage(&mut self, trim: f32, width: f32, elapsed: f64) {
        let slot = &mut self.trace.rows[self.trace.pos];
        let h = &mut slot.h;
        if self.target.habitat != nature::OFF {
            self.landscape
                .reserve(self.score.lead_rest(h.step as u8, h.bpm));
            for note in &slot.notes[..h.events as usize] {
                if note.row == 5. {
                    self.landscape.direction(note.seconds + note.delay);
                }
            }
        }
        self.landscape.report(h);
        let selected = self.preview.selected;
        h.solo = selected.map_or(0, stage::flag) as f32;
        h.manual = self
            .preview
            .guest(self.score.group())
            .map_or(0, stage::flag) as f32;
        h.dry = self.room.audition();
        [h.hall_body, h.hall_air] = self.room.decay_times();
        h.target = self.target.mix.mode() as f32;
        h.glide = self.since_change as f32;
        h.trim = trim;
        h.depth_now = self.contour.far;
        h.shade_now = self.contour.light;
        h.width = width;
        h.master_cut = -(1. - self.cutoff).ln() * self.wave.rate / std::f32::consts::TAU;
        h.elapsed = elapsed.max(0.) as f32;
        let (at, notes) = self.trace.bridge;
        if notes[0] != 0 && elapsed - at < 8. {
            h.bridge_at = at as f32;
            [h.bridge_1, h.bridge_2, h.bridge_3, h.bridge_4] = notes.map(|n| n as f32);
        }
        self.stage.describe(&mut slot.channels);
        self.room
            .console
            .describe(self.wave.rate, &mut slot.channels);
        let [strings, solids, bass, keys, veil, _, halo, drums, wind] = self.sound.levels();
        for (c, level) in slot
            .channels
            .iter_mut()
            .zip([bass, drums, strings, keys, solids, veil, wind, halo])
        {
            c.level = level;
        }
    }
    fn render(&mut self, frames: usize) {
        self.block::<true>(frames)
    }
    fn block<const AUDIO: bool>(&mut self, frames: usize) {
        self.score.event = 0;
        self.controls(frames);
        let m = self.sound.mix;
        let levels = self.sound.levels();
        let [_, _, _, _, _, width, halo, drums, _] = levels;
        // Match the perceived level of sparse arrangements. Bass and
        // percussion recede before the quieter bowed players move closer.
        let trim = 1.32 + 2.67 * m.still + 1.77 * m.sleep + 0.83 * m.neon;
        // The four-on-the-floor rhythm has a higher duty cycle. Match
        // its perceived level while leaving crest factors untouched.
        let listening_gain = trim * (1. - 0.36 * m.pulse);
        let pulse = drums * 1.32 / trim;
        let mut render_mix = m;
        render_mix.light = (m.light + 0.76 * m.neon * (self.contour.light - 0.5)).clamp(0., 1.);
        let bow = self.movement * (0.76 + 0.48 * self.contour.light);
        for i in 0..frames {
            let start = self.score.event == 0;
            self.score.tick(
                m,
                AUDIO.then_some(&mut self.ensemble),
                &self.wave,
                &mut self.trace,
                i,
            );
            if start && self.score.event != 0 {
                // A family takes over on the performed downbeat, including
                // one landing in the middle of a callback. Preserve filter
                // state and slew only the frames not yet rendered.
                let slot = &self.trace.rows[self.trace.pos];
                if AUDIO && self.meter.enabled {
                    self.meter
                        .read_material(&self.score, &self.trace.rows[0], slot.h.step);
                    self.meter.performed(slot, self.wave.rate);
                }
                let now = &slot.h;
                if now.step == 0. {
                    if now.bar == 1. {
                        self.stage.lead = self.score.lead();
                        self.stage
                            .update(self.preview.selected, m.depth, m.space, frames, true);
                    }
                    self.room
                        .console
                        .update(self.score.program(), self.wave.rate, frames - i);
                }
                self.record_stage(
                    listening_gain,
                    width,
                    self.elapsed - (frames - i) as f64 / self.wave.rate as f64,
                );
            }
            if !AUDIO {
                self.room.console.advance_curves();
                continue;
            }
            let mut parts = self
                .ensemble
                .render(&self.wave, render_mix, levels, bow, trim);
            self.repeats.apply(
                &mut parts[Part::Pluck as usize],
                m.pulse * self.score.repeats(),
            );
            let mut grain_input = [0.; 2];
            if self.preview.selected.is_some() || self.preview.active() {
                self.preview.mix(
                    self.score.group(),
                    self.score.chord().unwrap(),
                    &self.wave,
                    &mut parts,
                );
            }
            for j in 0..2 {
                // A whole attack repeated backwards reads as a second
                // mallet strike. Feed mostly the continuous parts.
                for (stem, send) in parts[Part::Pluck as usize..=Part::Wind as usize]
                    .iter_mut()
                    .zip(GRAIN_SEND)
                {
                    grain_input[j] += stem[j] * send;
                }
            }
            parts[Part::Mist as usize] = self
                .halo
                .process(grain_input, m.sleep, m.energy)
                .map(|x| x * halo * 1.39);
            let mut contact = [0.; 2];
            self.ensemble
                .circuit
                .drums(pulse, &mut parts[Part::Kit as usize], &mut contact);
            let pump = self.ensemble.circuit.pump;
            for (j, stem) in parts.iter_mut().enumerate() {
                let weight = if j == Part::Kit as usize {
                    0.
                } else if j == Part::Bass as usize {
                    0.23 + 0.21 * m.pulse
                } else {
                    0.20 + 0.19 * m.pulse
                };
                for sample in stem {
                    *sample *= 1. - weight * pump * drums;
                }
            }
            let measure = self.meter.enabled && i.is_multiple_of(8);
            if measure {
                // Draw the kick on its actual attack. The smoothed sidechain
                // reaches its maximum later and can straddle display frames.
                self.meter
                    .push(&parts, self.ensemble.circuit.kick_envelope * drums, contact);
            }
            // Both perspectives use this exact performance. Keep the wet
            // path running throughout an A/B so no reverb tail is lost.
            let reference = self.room.reference(&parts);
            self.room.console.tracks(&mut parts);
            for (track, send) in parts[Part::Pluck as usize..=Part::Wind as usize]
                .iter_mut()
                .zip(GRAIN_SEND)
            {
                let amount = 1. - 0.17 * halo * send;
                track[0] *= amount;
                track[1] *= amount;
            }
            let mut sends = self.stage.mix(parts);
            sends.reference = reference;
            if self.stage.back_wall > 0.00001 {
                for (hall, source) in sends.hall.iter_mut().zip(contact) {
                    *hall += self.stage.contact_send() * source;
                }
            }
            // A distant source, outside the ensemble. It shares the room,
            // never the musical delay, grain buffer or beat detector.
            for (i, sound) in self.landscape.next(&self.wave).into_iter().enumerate() {
                sends.direct[i] += sound;
                sends.reference[i] += sound;
                sends.hall[i] += sound * (m.space * 0.48);
            }
            let [l, r] = self
                .room
                .process(sends, m.space, width, self.cutoff, listening_gain);
            if measure {
                self.meter.reflected(self.room.delay_return());
            }
            self.trace.observe(&parts, &sends, [l, r]);
            self.out[i] = l;
            self.out[i + BLOCK] = r;
        }
    }
}

mod api {
    use super::*;
    use std::cell::RefCell;
    thread_local! {
        static STATE:RefCell<Option<Engine>>=const {RefCell::new(None)};
        static PARAMS:RefCell<[f32;CONTROLS]>=const {RefCell::new([0.;CONTROLS])};
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_fields(group: usize) -> *const u8 {
        trace::Recorder::field(group).as_ptr()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_length(group: usize) -> usize {
        trace::Recorder::field(group).len()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_count(group: usize) -> usize {
        trace::Recorder::count(group)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_stride() -> usize {
        std::mem::size_of::<trace::Slot>() / std::mem::size_of::<f32>()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_watch(on: u32) {
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().trace.watch(on != 0));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_position() -> u32 {
        STATE.with_borrow(|s| {
            let trace = &s.as_ref().unwrap().trace;
            if !trace.ready {
                return 0;
            }
            let h = &trace.rows[trace.pos].h;
            0x8000 | trace.pos as u32 | ((h.offset as u32) << 4)
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_snapshot(full: u32) -> *const f32 {
        STATE.with_borrow_mut(|s| {
            let e = s.as_mut().unwrap();
            let trace = &mut e.trace;
            if full != 0 {
                trace.project(
                    &e.score,
                    trace::Forecast::new(e.sound, e.target, e.elapsed, e.since_change, e.wave.rate),
                );
                trace.rows.as_ptr().cast()
            } else {
                std::ptr::from_ref(&trace.rows[trace.pos]).cast()
            }
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn parameter_count() -> usize {
        CONTROLS
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn compare(dry: u32) {
        STATE.with_borrow_mut(|s| {
            let e = s.as_mut().unwrap();
            e.room.listen(dry != 0, e.elapsed == 0.);
        });
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn parameters() -> *mut f32 {
        PARAMS.with_borrow_mut(|p| p.as_mut_ptr())
    }
    fn sound() -> Tone {
        PARAMS.with_borrow(Tone::read)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn start_traits(seed: u32) -> u32 {
        launch::signature(seed, sound())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn opening_cast(seed: u32) -> u32 {
        launch::opening_cast(seed, sound().mix.mode())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn choose_start(
        seed: u32,
        recent: u32,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        minimal: u32,
        dub: u32,
        deep: u32,
        house: u32,
        heard_0: u32,
        heard_1: u32,
        heard_2: u32,
        heard_3: u32,
        heard_4: u32,
        heard_5: u32,
        older: u32,
    ) -> u32 {
        launch::choose(
            seed,
            sound(),
            recent,
            [a, b, c, d],
            [minimal, dub, deep, house],
            [heard_0, heard_1, heard_2, heard_3, heard_4, heard_5],
            older,
        )
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn init(rate: f32, seed: u32) -> *const f32 {
        let engine = Engine::new(rate, seed, sound());
        // Compile the first Pulse downbeat before the worklet starts.
        // The forecast uses a copy. It can't advance the transport,
        // touch an instrument or publish a note to the inspector.
        if engine.sound.mix.pulse == 0. {
            let mut tone = engine.sound;
            tone.mix.pulse = 1.;
            tone.mix.neon = 0.;
            tone.mix.sleep = 0.;
            tone.mix.still = 0.;
            let first = trace::Forecast::new(tone, tone, 0., 0., rate);
            engine.score.project(first, &mut [trace::Slot::default()]);
        }
        STATE.with_borrow_mut(|s| s.insert(engine).out.as_ptr())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn change() {
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().set(sound()));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn solo(id: u32) {
        let part = match id {
            6 => Some(Part::Pluck),
            7 => Some(Part::Wood),
            8 => Some(Part::Bass),
            9 => Some(Part::Keys),
            10 => Some(Part::Bow),
            16 => Some(Part::Wind),
            _ => None,
        };
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().preview.selected = part);
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn vary(seed: u32) {
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().score.vary(seed));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn render(n: usize) {
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().render(n.min(BLOCK)));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn tempo() -> f32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().sound.mix.bpm)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn trace_bar() -> u32 {
        // Only the isolated inspector instance calls this. Run the
        // original step clock, arrangement, gestures and stage controls.
        // Keep metering off: no signal was measured. Nature in the slow
        // scores is sample driven and uses the ordinary rendering path.
        STATE.with_borrow_mut(|s| {
            let e = s.as_mut().unwrap();
            let pulse = e.target.mix.pulse > 0.5;
            for _ in 0..(e.wave.rate as usize * 12 / BLOCK) {
                if pulse {
                    e.block::<false>(BLOCK);
                } else {
                    e.render(BLOCK);
                }
                if e.score.event != 0 && e.trace.pos == 0 {
                    return 1;
                }
            }
            0
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pulse_position() -> u32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().score.pulse_position())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pulse_grid(row: u32) -> u32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().score.club.grid(row) as u32)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn score_step() -> u32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().score.event)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pulse_grounds() -> u32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().score.club.grounds())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn track() -> u32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().score.club.title())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn group() -> u32 {
        STATE.with_borrow(|s| s.as_ref().unwrap().score.group() as u32)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn solo_mask() -> u32 {
        STATE.with_borrow(|s| {
            s.as_ref()
                .unwrap()
                .preview
                .selected
                .map_or(0, crate::stage::flag) as u32
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn watch(on: u32) {
        STATE.with_borrow_mut(|s| {
            let e = s.as_mut().unwrap();
            e.meter = meter::Meter::default();
            e.meter.enabled = on != 0;
        });
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn meter() -> *const f32 {
        STATE.with_borrow_mut(|s| {
            let e = s.as_mut().unwrap();
            let chord = if e.sound.mix.neon > 0. {
                e.ensemble.chord_gains()
            } else {
                [0.; 3]
            };
            e.meter.scene(e.sound.mix, e.ensemble.bow_tone(), chord);
            e.meter.finish(e.wave.rate)
        })
    }
}

#[cfg(test)]
mod audition;
#[cfg(test)]
mod dry;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod realtime;
