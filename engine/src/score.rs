#[derive(Clone, Copy, Default)]
pub struct Mix {
    pub pulse: f32,
    pub neon: f32,
    pub still: f32,
    pub sleep: f32,
    pub energy: f32,
    pub settled: f32,
    pub light: f32,
    pub space: f32,
    pub depth: f32,
    pub variety: f32,
    pub bpm: f32,
}

impl Mix {
    pub fn mode(self) -> u8 {
        if self.pulse > 0.5 {
            2
        } else if self.neon > 0.5 {
            3
        } else if self.sleep > 0.5 {
            1
        } else {
            0
        }
    }
    pub fn blend(&mut self, target: Self, k: f32) {
        fn slew(x: &mut f32, y: f32, k: f32) {
            *x += (y - *x) * k;
        }
        slew(&mut self.pulse, target.pulse, k);
        slew(&mut self.neon, target.neon, k);
        slew(&mut self.still, target.still, k);
        slew(&mut self.sleep, target.sleep, k);
        self.settled = target.settled;
        slew(&mut self.energy, target.energy, k);
        slew(&mut self.light, target.light, k);
        slew(&mut self.space, target.space, k);
        slew(&mut self.depth, target.depth, k);
        slew(&mut self.variety, target.variety, k);
    }
}

mod chamber;
use crate::{
    arrangement::Arrangement,
    expression::Expression,
    harmony::{Scene, in_register},
    instruments::Ensemble,
    phrase::{Bar, Idea, Phrase},
    stage::Part,
    synth::{Bank, Colour, Note, Random, Wave},
    trace::Output,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScoreKind {
    Acoustic,
    Pulse,
    Neon,
}
impl ScoreKind {
    // During rapid changes no requested family may hold a majority.
    // Keep the current players until the next family takes the downbeat.
    fn next(self, m: Mix) -> Self {
        if m.neon > 0.5 {
            Self::Neon
        } else if m.pulse > 0.5 {
            Self::Pulse
        } else if m.pulse + m.neon < 0.5 {
            Self::Acoustic
        } else {
            self
        }
    }
}

#[derive(Clone)]
pub struct Score {
    pub club: crate::pulse::Pulse,
    pub plan: crate::pulse::Playlist,
    hands: crate::circuit::Hands,
    pub(super) casting: crate::timbre::Casting,
    active: ScoreKind,
    neon: crate::neon::Neon,
    composer: Random,
    tree: crate::direction::Tree,
    player: Random,
    expression: Expression,
    pub moment: crate::movement::Moment,
    pub contour: crate::expression::Contour,
    seed_next: Option<u32>,
    entering: Option<u32>,
    key: i32,
    idea: Option<Idea>,
    phrase: Option<Phrase>,
    chamber: chamber::Chamber,
    scene: Scene,
    held: [i32; 3],
    ripple: f32,
    pedal: i32,
    form: Arrangement,
    section: usize,
    bar: usize,
    step: u8,
    remaining: f64,
    pub enabled: u8,
    pub event: u32,
    count: u32,
    pub seed: u32,
}
impl Score {
    pub(crate) fn opening(seed: u32) -> (Random, i32) {
        let mut composer = Random::new(seed);
        let key = composer.choose(&[34, 36, 38, 39, 41, 43]);
        (composer, key)
    }
    pub fn new(seed: u32, plan: crate::pulse::Playlist) -> Self {
        let (composer, key) = Self::opening(seed);
        let mut preview = composer;
        Self {
            club: crate::pulse::Pulse::new(preview.next(), key, plan),
            plan,
            hands: Default::default(),
            casting: Default::default(),
            active: ScoreKind::Acoustic,
            neon: crate::neon::Neon::new(seed, key),
            composer,
            tree: Default::default(),
            player: Random::new(seed ^ 0x047254ea),
            expression: Expression::default(),
            moment: Default::default(),
            contour: Default::default(),
            seed_next: None,
            entering: None,
            key,
            idea: None,
            phrase: None,
            chamber: Default::default(),
            scene: Scene::Still,
            held: [0; 3],
            ripple: 0.,
            pedal: 0,
            form: Arrangement::new(seed),
            section: 0,
            bar: 0,
            step: 0,
            remaining: 0.,
            enabled: 127,
            event: 0,
            count: 0,
            seed,
        }
    }
    pub fn vary(&mut self, seed: u32) {
        self.seed_next = Some(seed);
    }
    /// Reserve the record and its clock together. An outgoing phrase
    /// can keep consuming its own random stream before the downbeat.
    pub fn arm(&mut self, plan: crate::pulse::Playlist) -> Option<f32> {
        if self.active == ScoreKind::Pulse {
            return None;
        }
        let mut preview = self.composer;
        let seed = self.seed_next.unwrap_or_else(|| preview.next());
        self.entering = Some(seed);
        Some(plan.pace(seed))
    }
    pub fn repeats(&self) -> f32 {
        if self.active == ScoreKind::Pulse {
            self.club.repeats()
        } else {
            0.
        }
    }
    pub fn roster(&mut self, m: Mix, target: crate::Tone) {
        // Keep the current players available until the new score
        // can take the next downbeat. A fader edit in place is immediate.
        if self.count == 0
            || self.active != ScoreKind::Acoustic
            || target.mix.mode() < 2
            || self.active.next(m) != self.active
        {
            self.enabled = target.enabled;
        }
    }
    // Zero means that the first bar of Pulse has yet to reach the output.
    pub fn pulse_position(&self) -> u32 {
        if self.active != ScoreKind::Pulse {
            return 0;
        }
        self.club.bar_number() << 4 | u32::from(self.step.wrapping_sub(1) & 15)
    }
    pub fn group(&self) -> u8 {
        use crate::stage::flag;
        self.enabled
            & match self.active {
                ScoreKind::Acoustic => self.form.group,
                ScoreKind::Neon => {
                    flag(Part::Bass) | flag(Part::Bow) | flag(Part::Keys) | flag(Part::Pluck)
                }
                ScoreKind::Pulse => {
                    flag(Part::Bass) | flag(Part::Kit) | flag(Part::Keys) | flag(Part::Pluck)
                }
            }
    }
    pub fn program(&self) -> crate::mix::Program {
        use crate::mix::Program;
        match self.active {
            ScoreKind::Acoustic => Program::Acoustic,
            ScoreKind::Pulse => Program::Pulse(self.club.cues()),
            ScoreKind::Neon => Program::Neon(self.neon.cues()),
        }
    }
    pub fn lead(&self) -> Option<Part> {
        match self.active {
            ScoreKind::Acoustic => self.form.melody,
            // Both keyboards sit in the groove. Their rhythmic accents
            // should not push the other sources behind a permanent soloist.
            ScoreKind::Pulse => None,
            ScoreKind::Neon => Some(Part::Keys),
        }
    }
    pub(crate) fn materials(&self, bar: &crate::trace::Slot) -> [crate::material::Material; 2] {
        use crate::material::{Material, Opening};
        let head = match self.active {
            ScoreKind::Pulse => return self.club.materials(),
            ScoreKind::Acoustic => {
                let mut notes = Opening::default();
                for measure in &self.phrase.as_ref().unwrap().bars {
                    notes.measure(measure.line.iter().map(|note| (note.when, note.pitch)));
                }
                notes
            }
            ScoreKind::Neon => self.neon.opening(),
        };
        let support = std::array::from_fn(|i| {
            let point = bar.sequence[i * 2];
            Material::harmony(point.root as i32, point.chord as u16)
        });
        [head.finish(support); 2]
    }
    pub fn chord(&self) -> Option<crate::harmony::Chord> {
        match self.active {
            ScoreKind::Acoustic => self.phrase.as_ref().map(|p| p.bars[self.bar].chord),
            ScoreKind::Neon => Some(self.neon.chord),
            ScoreKind::Pulse => Some(self.club.chord),
        }
    }

    fn begin_bar(&mut self, m: Mix, b: &mut Output) {
        let scene = if m.sleep > 0.5 {
            Scene::Sleep
        } else {
            Scene::Still
        };
        let previous = self.phrase.as_ref().map(|p| p.bars[self.bar]);
        let restart = self.seed_next.is_some() || scene != self.scene || previous.is_none();
        if let Some(seed) = self.seed_next.take() {
            self.composer = Random::new(seed);
            self.player = Random::new(seed ^ 0x047254ea);
            self.form = Arrangement::new(seed);
            self.key = in_register(self.key + self.composer.choose(&[-5, 5]), 33);
        }
        if self.scene != scene {
            b.hold(&[], self.held, m.sleep, 0., 0);
            b.lift_pedal();
            self.held = [0; 3];
            self.pedal = 0;
        }
        self.scene = scene;
        self.bar = if restart { 0 } else { (self.bar + 1) % 8 };
        if self.bar == 0 {
            self.section = if restart { 0 } else { (self.section + 1) % 4 };
            if self.section == 0 {
                self.casting
                    .begin(self.seed, self.count, u8::from(scene == Scene::Sleep));
                b.cast = self.casting.active;
            }
            if restart {
                self.tree = Default::default();
                self.idea = Some(Idea::new(&mut self.composer, scene));
            }
            let idea = self.idea.as_mut().unwrap();
            if self.section == 0 && !restart {
                idea.evolve(&mut self.composer);
            }
            idea.plan(&mut self.composer, &mut self.tree, self.section, m);
        }
        let idea = self.idea.as_ref().unwrap();
        self.form
            .bar(m, scene, self.enabled, idea.entrance, idea.palette);
        if self.bar == 0 {
            self.phrase = Some(Phrase::write(
                *idea,
                scene,
                self.key,
                self.section,
                previous,
                self.form.intro,
            ));
        }
        let score = self.phrase.as_ref().unwrap().bars[self.bar];
        self.expression = Expression::write(self.section, self.bar);
        self.moment = self
            .idea
            .as_ref()
            .unwrap()
            .map
            .at((self.section * 8 + self.bar) as u32);
        if self.form.melody.is_some() {
            self.idea.as_mut().unwrap().theme.listen(
                self.moment.at,
                self.scene == Scene::Sleep,
                score.line,
            );
        }
        b.retain(score.chord.mask, 0.083 + 0.12 * m.sleep);
        let previous_bass = self.pedal;
        if restart {
            self.chamber = Default::default();
        }
        self.sustain(score, previous, m, b);
        self.score_keys(score, previous_bass);
    }

    pub fn approach_neon(&self, mix: Mix, orchestra: &mut Ensemble) -> [i32; 4] {
        if self.active != ScoreKind::Neon
            && let Some(c) = self.chord()
        {
            let pitches = orchestra.bridge(
                self.neon.bridge(c),
                0.43 + 0.57 * mix.pulse - 0.17 * mix.sleep,
            );
            return [pitches[0], pitches[1], 0, 0];
        }
        [0; 4]
    }
    pub fn carry(&self, b: &mut Bank, w: &Wave, strength: f32) -> [i32; 4] {
        let mut played = [0; 4];
        if self.active != ScoreKind::Pulse {
            return played;
        }
        let c = self.club.chord;
        for (i, pitch) in [c.bass, c.support].into_iter().enumerate() {
            played[i] = in_register(pitch, 45 + i as i32 * 8);
            b.play(
                Note {
                    gate: None,
                    midi: played[i],
                    colour: Colour::Felt,
                    gain: 0.027 * strength,
                    velocity: 0.31,
                    tone: 0.18,
                    pan: if i == 0 { -0.19 } else { 0.23 },
                    rise: 0.48,
                    fall: 4.46,
                    delay: 0.09 * i as f32,
                },
                w,
                self.casting.active.voice(7).physical(),
            );
        }
        played
    }
    fn sustain(&mut self, bar: Bar, old: Option<Bar>, m: Mix, b: &mut Output) {
        let start = old.is_none();
        let quiet = if self.scene == Scene::Sleep { 1. } else { 0. };
        let calm = 1. - m.pulse;
        let expression = self.expression;
        // Keep the actual oscillations across the bar. A key change,
        // the performer becoming unavailable or a mode exit lifts the pedal.
        let root = if self.scene == Scene::Sleep {
            self.key
        } else {
            bar.chord.bass
        };
        let home = in_register(root, 31);
        let bass = if calm > 0.38
            && self.group() & crate::stage::flag(Part::Bass) != 0
            && bar.chord.contains(home)
        {
            home
        } else {
            0
        };
        if self.pedal != bass {
            if bass == 0 {
                b.lift_pedal();
            } else {
                b.play(
                    Note {
                        gate: None,
                        midi: bass,
                        colour: Colour::Bass,
                        velocity: 0.26 + 0.18 * bar.energy,
                        gain: (0.013 + 0.021 * quiet) * [1., 0.78, 1.08, 1.18][bar.palette],
                        pan: 0.,
                        rise: if start {
                            0.37 + 0.39 * quiet
                        } else {
                            0.84 + quiet * 0.64
                        },
                        fall: 0.88 + quiet * 0.33,
                        tone: m.light * 0.68,
                        delay: 0.,
                    },
                    1,
                );
            }
            self.pedal = bass;
        }
        // Draw the three bow gestures in performance order, once. The
        // singer can now be phrased before choosing any desk's register.
        let strings = self.group() & crate::stage::flag(Part::Bow) != 0;
        let gestures: [[f32; 3]; 3] = std::array::from_fn(|_| {
            let mut draw = |take: bool| {
                if strings && take {
                    self.player.unit()
                } else {
                    0.
                }
            };
            [draw(!start), draw(!start), draw(true)]
        });
        self.chamber.melody.advance(60. / m.bpm.max(1.), 0.);
        if let Some(colour) = self.form.singer_colour() {
            for (i, event) in bar.line.iter().enumerate().take_while(|(_, n)| n.pitch > 0) {
                let n = self.voice(i, colour, &bar, m);
                self.chamber.melody.write(event.when, n, n.delay);
            }
        }
        self.chamber.presence = self.chamber.melody.presence();
        self.chamber.voicing = Default::default();
        if !strings {
            b.hold(&[], self.held, quiet, 0., 0);
            self.ripple = 0.;
            self.held = [0; 3];
            return;
        }
        let opening = self.idea.as_ref().unwrap().entrance;
        let initial = [[53, 60, 67], [56, 63, 72], [47, 54, 61], [49, 60, 70]][opening];
        let centres = if self.scene == Scene::Sleep {
            [[48, 55, 63], [50, 57, 66], [51, 60, 64], [48, 57, 62]][bar.palette]
        } else {
            [[52, 62, 67], [53, 61, 70], [55, 60, 66], [51, 58, 65]][bar.palette]
        };
        let line = &self.chamber.presence;
        let v = line.voices(
            bar.chord,
            bar.next,
            crate::ensemble::Desks {
                centres,
                first: initial,
                last: self.held,
                keep: if self.scene == Scene::Sleep { 23 } else { 12 },
                bass: self.pedal,
            },
        );
        let notes = [v.low, v.mid, v.high].map(|p| p as i32);
        self.chamber.voicing = v;
        // Grow through a sustained harmony and ease off into a new
        // chord. Common tones carry the sound across the change.
        let motion = 0.67 + 0.43 * self.moment.pressure + 0.10 * f32::from(bar.hold);
        let tint = self
            .moment
            .quiet(self.scene == Scene::Sleep, m.settled)
            .light;
        let dynamic = [0.94, 1.12, 0.65, 1.][self.section]
            * motion
            * expression.cushion
            * (0.46 + 0.54 * bar.direction.dynamics())
            * (0.96 + 0.10 * tint)
            * (1. - 0.26 * quiet * m.settled);
        // Leave the sung octave free. Each desk keeps playing its own
        // wave, but its level moves gently out of the melody's way.
        let clear = 0.97 - 0.35 * line.fraction;
        // Settle into the background before a phrase. The presence
        // includes held syllables crossing the bar, not just attacks.
        let dynamic = dynamic * (1. - m.still * (0.06 + 0.28 * line.fraction.sqrt()));
        let dynamic = dynamic * (1. - (m.still + 0.77 * m.sleep) * (1. - clear));
        let (entry, reach, lift) = [
            ([0., 0.12, 0.34], [1., 1., 1.], [1., 1., 1.]),
            ([1.83, 0.88, 0.], [0.75, 0.95, 1.24], [1.43, 0.99, 0.65]),
            ([0., 1.47, 2.60], [1.34, 0.92, 0.77], [0.85, 1.14, 1.39]),
            ([1.35, 0., 2.37], [0.93, 1.15, 0.89], [1.34, 0.61, 1.18]),
        ][opening];
        let commands: [Note; 3] = std::array::from_fn(|i| {
            let midi = notes[i];
            let delay = if start {
                (entry[i] * (1. + 0.43 * quiet)).min(182. / m.bpm.max(1.))
            } else {
                gestures[i][0] * (0.31 + quiet * 0.48)
            };
            let mut gain = [0.010 + 0.008 * quiet, 0.023, 0.019 - quiet * 0.003][i];
            gain *= 1. - (m.still + 0.55 * m.sleep) * line.shade(midi);
            if !bar.next.contains(midi) {
                gain *= 0.82;
            }
            let shape = [
                [1., 1., 0.8],
                [0.70, 0.94, 1.25],
                [1., 1.10, 0.74],
                [1.4, 0.9, 0.82],
            ][bar.palette][i];
            Note {
                gate: None,
                midi,
                velocity: (0.20 + 0.27 * bar.energy) * (0.89 + 0.25 * tint),
                colour: if quiet > 0.5 {
                    Colour::Felt
                } else {
                    Colour::Air
                },
                pan: [-0.11, 0.22, -0.17][i],
                gain: gain
                    * dynamic
                    * shape
                    * if start {
                        reach[i] * [1., 0.73, 0.96, 0.54][opening] * (1. + m.pulse * 0.67)
                    } else {
                        1.
                    },
                rise: if start {
                    (0.34 + 0.19 * i as f32 + quiet * 0.22) * (1. - 0.69 * m.pulse) * lift[i]
                } else {
                    0.91 + quiet * 0.68 + gestures[i][1] * 0.64
                },
                fall: 0.93 + 0.33 * quiet + gestures[i][2] * 0.22,
                tone: (m.light
                    * (0.72 + 0.28 * bar.energy)
                    * [0.69, 1.21, 1.35, 0.86][bar.palette])
                    .min(1.),
                delay,
            }
        });
        self.ripple = ([0., 0.125, 0.46, 0.74][bar.palette]
            * (0.51 + m.light)
            * (0.65 + bar.energy)
            * (1. - quiet * (2. * m.settled).min(1.)))
        .min(1.);
        // A single low bow can carry the first breath. The remaining
        // desks enter on the next written chord, without a second attack
        // on an already sounding pitch. Keep the trace equal to the desks.
        let size = if start && opening == 2 { 1 } else { 3 };
        b.hold(
            &commands[..size],
            self.held,
            quiet,
            self.ripple,
            bar.palette,
        );
        self.held = std::array::from_fn(|i| if i < size { notes[i] } else { 0 });
    }

    fn voice(&mut self, i: usize, colour: Colour, bar: &Bar, m: Mix) -> Note {
        let event = bar.line[i];
        let next = bar.line.get(i + 1).filter(|n| n.pitch > 0);
        let part = colour.part();
        let (pan, rise, fall, gain) = match part {
            Part::Pluck => (
                -0.24,
                0.035 + 0.019 * m.still,
                0.42 + 0.43 * m.still,
                (0.006 + 0.011 * m.still) / (1. + 0.04 * (event.pitch - 69).max(0) as f32),
            ),
            Part::Wood => (0.21, 0.045, 1.74, 0.0175),
            Part::Wind => (
                -0.36,
                0.16 + 0.15 * m.still,
                0.81 + 0.52 * m.still,
                0.015 + 0.003 * m.still,
            ),
            Part::Keys if self.scene == Scene::Sleep => {
                let (rise, fall, gain) = match colour {
                    Colour::Tine => (0.47, 1.38, 0.031),
                    Colour::Harmonium => (0.58, 1.13, 0.033),
                    Colour::Grand => (0.45, 1.72, 0.047),
                    _ => (0.52, 1.78, 0.026),
                };
                (0.13, rise, fall, gain)
            }
            Part::Keys => (
                0.18,
                0.011 + 0.048 * m.still,
                0.69 + 0.83 * m.still,
                0.013 + 0.008 * m.still,
            ),
            _ => unreachable!(),
        };
        use crate::rhythm::Art;
        let touch = match event.value.art {
            Art::Sync => 0.96,
            Art::Short => 0.74,
            Art::Landing => 0.93,
            _ => 0.88,
        };
        let touch = if event.value.art == Art::Line {
            touch + 0.098 * m.still
        } else {
            touch
        };
        let beat = 60. / m.bpm.max(1.);
        let mut gate = event.value.play(event.when, beat, 0., touch);
        // A gesture leans into its middle and relaxes on the last
        // syllable. Keep the wide, isolated entries of the nocturne.
        let (weight, lag) = match (self.scene, i, next) {
            (Scene::Sleep, ..) => (1., 0.),
            (_, 0, None) if event.reply => (0.89, 0.11),
            (_, 0, None) => (1., 0.06),
            (_, 0, Some(_)) => (0.87, 0.068),
            (_, _, Some(_)) => (1.08, 0.012),
            (_, _, None) if event.pitch < bar.line[i - 1].pitch => (0.84, 0.14),
            _ => (0.97, 0.089),
        };
        let delay = beat * lag + self.player.unit() * (0.027 + 0.773 * m.sleep);
        let tint = if part == Part::Wood {
            1. / (1. + (event.pitch - 65).max(0) as f32 * 0.065)
        } else {
            1.
        };
        // The grand can enter over just the pedal and one rising string.
        // Let its first note settle into that chord before the normal lift.
        let opening_grand = self.scene == Scene::Sleep
            && self.count == 1
            && i == 0
            && matches!(colour, Colour::Grand);
        let emphasis = if opening_grand {
            0.755
        } else if self.scene == Scene::Sleep && self.count <= 4 {
            1.18
        } else {
            1.
        };
        let rise = if opening_grand { 0.75 } else { rise };
        let level = (1. - m.sleep * m.settled * 0.62)
            * emphasis
            * (1. - m.sleep * m.settled * 0.64)
            * self.expression.lead
            * (0.86 + 0.14 * self.form.intensity)
            * tint
            * gain
            * weight
            * event.strength
            * if event.reply { 0.91 } else { 1. }
            * (0.81 + 0.30 * bar.energy)
            * (1. - 0.39 * m.sleep);
        let mut note = Note {
            gate: Some(gate),
            midi: event.pitch,
            velocity: (0.14
                + 0.46 * event.strength * event.strength
                + 0.22 * bar.energy
                + 0.045 * self.player.signed())
                * weight
                * (1. - (0.04 + 0.46 * m.settled) * m.sleep - 0.33 * m.still),
            colour,
            pan: pan + self.player.signed() * 0.12,
            gain: level * (0.91 + 0.16 * self.player.unit()),
            rise: rise * (0.72 + 0.39 * event.strength),
            fall: fall * (0.89 + 0.19 * self.player.unit()) * (1.91 + 0.64 * m.sleep),
            tone: m.light,
            delay: delay + 0.014 * self.player.unit(),
        };
        // Human timing must not put one finger behind the next note.
        let mut boundary = 16;
        if let Some(n) = next {
            boundary = n.when;
        } else if bar.next.contains(event.pitch)
            && let Some(b) = self.phrase.as_ref().unwrap().bars.get(self.bar + 1)
        {
            boundary += if b.line[0].pitch != 0 {
                b.line[0].when
            } else {
                16
            };
        }
        let available = f32::from(boundary - event.when) * beat * 0.25;
        note.delay = note
            .delay
            .min(0.43 * f32::from(boundary.min(16) - event.when) * beat * 0.25);
        gate.seconds = gate.seconds.min(available - note.delay - 0.01);
        note.gate = Some(gate);
        note
    }

    fn downbeat(&mut self, m: Mix, out: &mut Output) {
        self.count = self.count.wrapping_add(1);
        let prior = self.active;
        out.slot.h.requested = self.seed_next.is_some() as u8 as f32;
        if let Some(seed) = self.seed_next {
            self.seed = seed;
        }
        self.active = prior.next(m);
        if prior == ScoreKind::Acoustic && self.active != prior {
            out.hold(&[], self.held, 0., 0., 0);
            self.held = [0; 3];
            self.pedal = 0;
            out.lift_pedal();
        }
        if prior == ScoreKind::Pulse && self.active != prior {
            out.cut(0);
        }
        if prior == ScoreKind::Neon && self.active != prior {
            self.neon.release();
            out.release();
        }
        match self.active {
            ScoreKind::Neon => {
                if self.active != prior {
                    self.phrase = None;
                    self.form = Arrangement::new(self.composer.next());
                    out.retain(0, 0.58);
                }
                if let Some(seed) = self.seed_next.take() {
                    self.neon.vary(seed);
                }
            }
            ScoreKind::Pulse => {
                if self.active != prior {
                    let queued = self.seed_next.take();
                    let draw = queued.unwrap_or_else(|| self.composer.next());
                    let armed = self.entering.take();
                    if self.count != 1 || queued.is_some() || armed.is_some() {
                        self.club =
                            crate::pulse::Pulse::new(armed.unwrap_or(draw), self.key, self.plan);
                    }
                    self.casting.begin(self.seed, self.count, 2);
                    if self.count != 1 {
                        self.club.join_session();
                    }
                    self.phrase = None;
                } else if let Some(seed) = self.seed_next.take() {
                    self.club.vary(seed);
                }
                self.club.start_bar(m, self.plan);
                self.casting.blend(
                    self.seed,
                    self.count,
                    self.club.incoming_age(),
                    self.club.handoff() >> 8,
                );
                out.cast = self.casting.active;
                out.cut(self.club.chord.mask);
                if prior != self.active {
                    out.retain(0, 0.102);
                }
            }
            ScoreKind::Acoustic => {
                if prior == ScoreKind::Pulse {
                    self.form = Arrangement::new(self.composer.next());
                }
                self.begin_bar(m, out);
            }
        }
    }
    /// Only inspect attacks already written in the current phrase. At
    /// its end the next downbeat is a boundary, even if it may be empty.
    /// No projection, random draw or allocation is needed for the birds.
    pub fn lead_rest(&self, step: u8, bpm: f32) -> f32 {
        if self.active != ScoreKind::Acoustic || self.scene != Scene::Still {
            return 0.;
        }
        let bars = &self.phrase.as_ref().unwrap().bars[self.bar..];
        let mut boundary = 16 * bars.len().min(2);
        if self.form.melody.is_some() {
            for (i, bar) in bars.iter().take(2).enumerate() {
                for note in bar.line {
                    let at = 16 * i + note.when as usize;
                    if note.pitch != 0 && at > step as usize {
                        boundary = boundary.min(at);
                    }
                }
                if boundary < 16 {
                    break;
                }
            }
        }
        (boundary - step as usize) as f32 * 15. / bpm
    }

    pub fn tick(
        &mut self,
        m: Mix,
        orchestra: Option<&mut Ensemble>,
        w: &Wave,
        trace: &mut crate::trace::Recorder,
        offset: usize,
    ) {
        if self.remaining <= 0. {
            let slot = trace.begin(self.step, offset);
            let mut out = Output {
                cast: self.casting.active,
                live: orchestra.map(|voices| (voices, w)),
                slot,
            };
            let duration = self.advance(m, &mut out);
            self.remaining += duration;
        }
        self.remaining -= m.bpm as f64 / (15. * w.rate as f64);
    }
    pub fn project(&self, mut clock: crate::trace::Forecast, into: &mut [crate::trace::Slot]) {
        let mut cursor = self.clone();
        if clock.target.mix.pulse > 0.5 {
            cursor.plan = clock.target.plan;
        }
        let mut ticks = self.remaining;
        for slot in into {
            *slot = Default::default();
            let m = clock.next(ticks, slot);
            cursor.roster(m, clock.target);
            let mut out = Output {
                cast: cursor.casting.active,
                live: None,
                slot,
            };
            ticks = cursor.advance(m, &mut out);
        }
    }
    fn advance(&mut self, m: Mix, out: &mut Output) -> f64 {
        if self.step == 0 {
            self.downbeat(m, out);
        }
        self.event = (1 << 15) | ((self.step as u32) << 16);
        let swing = match self.active {
            ScoreKind::Neon => {
                let notes = self.neon.step(self.step, self.key, m);
                if self.step == 0 && self.neon.moment.at == 0 {
                    self.casting.begin(self.seed, self.count, 3);
                    out.cast = self.casting.active;
                }
                self.event |= (u32::from(notes.harmony.is_some()) * 33)
                    | (u32::from(notes.melody.is_some()) * 8)
                    | (u32::from(notes.figure.is_some()) * 4);
                self.neon.describe(self.step, self.key, &notes, out.slot);
                out.neon(notes);
                0.
            }
            ScoreKind::Pulse => {
                let notes = self.club.step(self.step, m);
                self.event |= self.club.handoff() | notes.attacks();
                self.club.describe(self.step, &notes, out.slot);
                self.club.ear(out.slot, notes.figure, self.step);
                out.pulse(notes, &mut self.hands);
                f64::from(self.club.swing)
            }
            ScoreKind::Acoustic => {
                let bar = self.phrase.as_ref().unwrap().bars[self.bar];
                self.describe(bar, out.slot);
                self.chamber.play(self.step, out);
                if let Some(note) = self.chamber.singer(self.step, self.scene) {
                    out.play(note, 3);
                    self.idea.as_mut().unwrap().hear(note.midi);
                }
                if self.step == 15 && self.bar != 7 {
                    out.retain(bar.next.mask, 0.10 + 0.17 * m.sleep);
                }
                0.
            }
        };
        let duration = if self.step.is_multiple_of(2) {
            1. + swing
        } else {
            1. - swing
        };
        let duration = if self.active == ScoreKind::Pulse {
            use crate::pulse::groove::advance;
            duration + advance(self.step) - advance(self.step + 1)
        } else {
            duration
        };
        if self.step == 0 {
            self.contour = match self.active {
                ScoreKind::Pulse => self.club.contour(),
                ScoreKind::Neon => self.neon.moment.neon(),
                ScoreKind::Acoustic => self.moment.quiet(self.scene == Scene::Sleep, m.settled),
            };
        }
        out.slot.register(out.cast);
        let h = &mut out.slot.h;
        h.shade = self.contour.light;
        h.perspective = self.contour.far;
        h.bar = self.count as f32;
        h.bass_voice = out.cast.voice(4).id();
        h.lead_voice = out.cast.voice(5).id();
        h.reply_voice = out.cast.voice(6).id();
        h.chord_voice = out.cast.voice(7).id();
        h.kick_voice = out.cast.voice(0).id();
        h.step = self.step as f32;
        h.seed_low = (self.seed & 0xffff) as f32;
        h.seed_high = (self.seed >> 16) as f32;
        h.bpm = m.bpm;
        h.swing = swing as f32;
        h.light = m.light;
        h.energy = m.energy;
        h.space = m.space;
        h.depth = m.depth;
        h.variation = m.variety;
        h.group = self.group() as f32;
        h.enabled = self.enabled as f32;
        h.ticks = duration as f32;
        h.queued = self.seed_next.is_some() as u8 as f32;
        out.slot.chord(self.chord().unwrap());
        self.step = (self.step + 1) % 16;
        duration
    }
}

#[cfg(test)]
impl Score {
    pub(super) fn neon_for_comparison(&mut self) -> &mut crate::neon::Neon {
        &mut self.neon
    }
}

impl Score {
    fn describe(&self, bar: Bar, out: &mut crate::trace::Slot) {
        if self.step == 0 {
            for (i, measure) in self.phrase.as_ref().unwrap().bars.iter().enumerate() {
                out.passage(i, measure.chord, 1);
            }
        }
        let idea = self.idea.as_ref().unwrap();
        out.movement(self.step, &idea.map, self.moment);
        let quote = self.form.melody.is_some() && bar.quote;
        idea.theme.describe(out, self.step, self.moment.at, quote);
        let h = &mut out.h;
        bar.direction.record(h);
        h.pedal = self.pedal as f32;
        h.tone = bar.palette as f32;
        h.ripple = self.ripple;
        h.mode = self.scene as u8 as f32;
        if self.count == 1 {
            h.entrance = 1. + idea.entrance as f32;
        }
        h.key = self.key as f32;
        h.section = self.section as f32;
        h.phrase = self.bar as f32;
        h.age = (self.section * 8 + self.bar) as f32;
        h.next_root = bar.next.bass as f32;
        h.lead = self.form.melody.map_or(0., |p| 1. + p as u8 as f32);
        h.companion = self.form.companion.map_or(0., |p| 1. + p as u8 as f32);
        h.main_patch = self.form.singer_colour().map_or(0., |c| c as u8 as f32);
        h.reply_patch = self.form.keyboard as u8 as f32;
        h.sparse = self.form.sparse as u8 as f32;
        h.lift = self.form.lift as u8 as f32;
        h.intro = self.form.intro as f32;
        h.intensity = self.form.intensity;
        [h.held_a, h.held_b, h.held_c] = self.held.map(|p| p as f32);
        h.sustain = bar.hold as u8 as f32;
        out.inversion = self.chamber.voicing;
        let mut attacks = 0u16;
        for note in bar.line {
            if note.pitch == 0 || self.form.melody.is_none() {
                continue;
            }
            attacks |= 1 << note.when;
            if note.value.across > 0 {
                h.sync_row = 5.;
                h.sync_at = (note.when + 1) as f32;
                h.sync_beat = note.value.across as f32;
            }
            if note.when == self.step {
                h.reply = note.reply as u8 as f32;
                h.lead_rule = if note.reprise {
                    2.
                } else if note.decision.count == 0. {
                    3.
                } else {
                    1.
                };
                out.choices[0] = note.decision.on(5);
            }
        }
        h.harmony = attacks as f32;
    }
}

#[cfg(test)]
mod tests;
