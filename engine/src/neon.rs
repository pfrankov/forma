//! A score in musical time. This module only writes notes and rests.
//! Oscillators, envelopes, filters and voice allocation live in instruments.
mod carry;
mod form;
mod passage;
use crate::{
    arpeggio::Figure,
    harmony::{Chord, in_register},
    instruments::{Events, Sound, Strike, Voicing},
    lane::Lane,
    score::Mix,
    synth::Random,
};
use carry::Suspension;
use form::{Act, Form};
#[derive(Clone)]
pub struct Neon {
    random: Random,
    ornaments: Random,
    catalogue: Random,
    form: Form,
    tree: crate::direction::Tree,
    director: Random,
    map: crate::movement::Movement,
    pub moment: crate::movement::Moment,
    head: [u8; 16],
    prepared: Option<Suspension>,
    last_hold: Option<(u32, i32, i32)>,
    resolution: Option<(Suspension, Voicing)>,
    sound: Sound,
    score: Random,
    figure: Figure,
    melody: Lane<Strike>,
    passage: passage::Passage,
    window: [u16; 3],
    reply: crate::lane::Counterline<(Strike, crate::trace::Rank), 4>,
    bars: u32,
    upper: [i32; 3],
    sounding: [i32; 3],
    pub chord: Chord,
}
impl Neon {
    pub fn new(seed: u32, key: i32) -> Self {
        let mut catalogue = Random::new(seed ^ 0x5b28562e);
        let mut ornaments = Random::new(seed ^ 0x749b2e31);
        let mut score = Random::new(seed ^ 0x7546ad49);
        let mut form = Form::write(&mut score);
        form.entry = (seed >> 7 & 3) as usize;
        let upper = [[49, 55, 64], [53, 63, 69], [47, 52, 59], [52, 58, 68]][form.entry];
        let map = crate::movement::Movement::neon(form.arch);
        Self {
            sound: catalogue.choose(&Sound::ALL),
            catalogue,
            form,
            map,
            moment: map.at(0),
            head: [0; 16],
            prepared: None,
            last_hold: None,
            resolution: None,
            tree: Default::default(),
            director: Random::new(seed ^ 0x5b296db7),
            score,
            figure: Figure::compose(&mut ornaments, 70),
            ornaments,
            melody: Lane::default(),
            passage: Default::default(),
            window: [0; 3],
            reply: Default::default(),
            random: Random::new(seed ^ 0x134acd70),
            bars: 0,
            upper,
            sounding: [0; 3],
            chord: Chord::new(key, 5, true),
        }
    }
    pub(crate) fn signature(&self, key: i32) -> u32 {
        let first = self.form.harmony(key, 0, Act::Opening);
        let second = self.form.harmony(key, 2, Act::Opening);
        crate::launch::pack([
            (first.bass - key).rem_euclid(12) as u8,
            self.form.entry as u8,
            self.form.colour as u8,
            self.sound as u8,
            (first.bass % 12) as u8,
            (second.bass % 12) as u8,
            self.form.rhythm as u8,
            self.form.contour as u8,
        ])
    }
    fn cycle(&mut self) {
        self.form.next(&mut self.score);
        self.map = crate::movement::Movement::neon(self.form.arch);
        self.head = [0; 16];
        self.prepared = None;
        self.resolution = None;
        let index = Sound::ALL.iter().position(|&s| s == self.sound).unwrap();
        let count = Sound::ALL.len();
        self.sound =
            Sound::ALL[(index + 1 + (self.catalogue.next() as usize) % (count - 1)) % count];
        let center = self.ornaments.choose(&[64, 66, 67, 69, 70]);
        self.figure = Figure::compose(&mut self.ornaments, center);
    }

    pub fn bridge(&self, from: Chord) -> [i32; 3] {
        from.voicing(self.upper, 73, from.bass, &Default::default())
            .0
    }
    pub fn release(&mut self) {
        self.bars = 0;
        self.sounding = [0; 3];
        self.last_hold = None;
        self.tree = Default::default();

        self.passage = Default::default();
        self.melody = Lane::default();
        self.reply = Default::default();
        self.cycle();
    }
    pub fn vary(&mut self, seed: u32) {
        self.random = Random::new(seed ^ 0x134acd70);
        self.director = Random::new(seed ^ 0x5b296db7);
        self.score = Random::new(seed ^ 0x7546ad49);
        self.catalogue = Random::new(seed ^ 0x5b28562e);
        self.ornaments = Random::new(seed ^ 0x749b2e31);
        self.release();
    }
    fn pressure(&self, bar: u32, act: Act) -> f32 {
        (self.form.pressure(bar, act) * (0.87 + 0.26 * self.moment.neon().light)).clamp(0.025, 1.)
    }
    pub fn cues(&self) -> crate::mix::Cues {
        // The sequencer has already advanced at step 16. Stay on the
        // sounded bar until its next first beat.
        let act = Act::at(self.moment.at as u32);
        let bar = self.moment.at as u32 % 16;
        crate::mix::Cues {
            light: (0.67 * self.form.pressure(bar, act) + 0.33 * self.moment.neon().light)
                .clamp(0.08, 0.95),
            distance: if act == Act::Distance && bar < 12 {
                1.
            } else {
                0.
            },
            focus: if act == Act::Distance {
                0.13
            } else {
                0.38 + 0.45 * self.form.pressure(bar, act)
            },
            sweep: 0.,
        }
    }
    fn plan(&mut self, key: i32, bar: u32, act: Act, beat: f32) {
        self.melody.advance(beat, 0.);
        let phrase = &self.passage.melody[bar as usize];
        let mut mask = phrase.attacks;
        while mask != 0 {
            let s = mask.trailing_zeros() as u8;
            mask &= mask - 1;
            let (note, decision) = phrase.at(s).unwrap();
            let pitch = decision.note();
            let level = (0.014 + 0.018 * note.touch)
                * [1., 1.15, 1.15][self.form.colour]
                * if self.form.entry != 0 && bar <= 2 {
                    0.81
                } else {
                    1.
                }
                * if act == Act::Return { 0.81 } else { 1. };
            let mut value = note.value;
            let mut limit = f32::INFINITY;
            let mut join = false;
            // Let the next finger close this gate. Include rubato so
            // that a short neighbouring note cannot be swallowed.
            if mask != 0 {
                let next = mask.trailing_zeros() as u8;
                let later = phrase.at(next).unwrap().0;
                let room = (next - s) * 2;
                join = room <= 14 && value.units + 4 >= room;
                value.units = if join {
                    room
                } else {
                    crate::rhythm::fit(value.units, room)
                };
                limit = (next - s) as f32 * beat * 0.25 + later.delay - note.delay;
            } else if bar % 2 == 1
                && (bar == 15 || !self.form.harmony(key, bar + 1, act).contains(pitch))
            {
                // Only a common tone can continue over a chord change.
                value.units = crate::rhythm::fit(value.units, (16 - s) * 2);
                limit = (16 - s) as f32 * beat * 0.25 - note.delay;
            }
            let mut time = value.play(s, beat, 0., note.gate);
            time.seconds = if join {
                limit - 0.007
            } else {
                time.seconds.min(limit - 0.007)
            };
            let mut strike = Strike::held(pitch, level, time.seconds, note.touch);
            strike.mark = time.note;
            self.melody.write(s, strike, note.delay);
        }
        self.reply = Default::default();
        self.window = [0; 3];
        if let Some(window) = self.form.figure(bar, act) {
            let attacks = self.melody.attacks;
            let raw = self.figure.rhythm(window);
            let mut free = raw & !(attacks | attacks >> 1 | attacks << 1);
            // An early figure borrows room from the following bars.
            // Three light pairs plus at most three touches per later bar.
            let early = act == Act::Opening && matches!(self.form.entry, 1 | 3);
            let limit = if (early && bar < 3)
                || self.form.direction(bar).action == crate::direction::Action::Space
            {
                2
            } else if attacks == 0 && !early {
                4
            } else {
                3
            };
            self.window = [raw, free, limit];
            let mut slots = 0;
            for _ in 0..limit {
                if free == 0 {
                    break;
                }
                let note = free.isolate_lowest_one();
                slots |= note;
                free &= !(note | note << 1 | note << 2);
            }
            self.reply = crate::lane::Counterline::write(slots, |step| {
                let sounding = if let Some((s, v)) = self.resolution
                    && step >= s.at
                {
                    v.upper.map(|n| n.pitch)
                } else {
                    self.sounding
                };
                let part = self.melody.counterpoint(step, sounding);
                let mut n = self.figure.play(step, self.chord, beat, window, part)?;
                if part.lead.left > 0. {
                    n.level *= 0.96;
                    n.colour *= 0.84;
                    n.seconds = n.seconds.min(part.lead.left + 0.10);
                } else if part.next != 0 && part.steps <= 4 {
                    n.level *= 0.89;
                    n.colour *= 0.86;
                } else if part.lead.pitch != 0 {
                    n.level *= 1.17;
                }
                n.level *= [1.68, 1.84, 1.72][self.form.colour];
                Some((n, self.figure.decision))
            });
        }
    }
    pub fn step(&mut self, step: u8, key: i32, m: Mix) -> Events {
        let mut events = Events::default();

        let bar = self.bars % 16;
        let seconds = 60. / m.bpm;
        let act = Act::at(self.bars);
        // A movement without the soloist. Open the register of just the
        // top chord tone. The centre recedes over the same low foundation.
        let distant = act == Act::Distance && bar < 12;
        if step == 0 {
            if bar == 0 && self.bars > 0 && act == Act::Opening {
                self.cycle();
            }
            self.resolution = None;
            self.moment = self.map.at(self.bars % 48);
        }
        if step == 0 && bar.is_multiple_of(2) {
            if bar == 0 {
                // The register of a new question can hear the preceding
                // cadence. The reprise keeps the entire original question.
                self.form.plan(
                    key,
                    act,
                    &mut self.tree,
                    m,
                    &mut self.director,
                    self.passage.last,
                );
                self.passage = self.form.passage(key, act, self.upper);
            }
            let c = self.form.harmony(key, bar, act);
            self.chord = c;
            self.upper = self.passage.upper(bar);
            let force = self.pressure(bar, act);
            let r = &mut self.random;
            let low = in_register(c.bass, 27);
            let bass = Strike::held(
                low,
                (0.0076 + 0.021 * force * force)
                    * match (act, bar) {
                        (Act::Opening, 8 | 10) | (Act::Return, 4 | 10) => 1.49,
                        (Act::Distance, 8 | 10) => 1.64,
                        _ => 1.,
                    }
                    * if distant {
                        0.63
                    } else if act == Act::Return {
                        1.6
                    } else {
                        1.
                    },
                seconds
                    * if distant {
                        5.6 + 2.1 * force
                    } else {
                        3.6 + 3.65 * force
                    },
                force,
            );
            let upper = std::array::from_fn(|i| {
                let pressure = (force + 0.20 * r.signed()).clamp(0.1, 0.94);
                let level = [0.014, 0.017, 0.016][i]
                    * (0.69 + 0.48 * pressure)
                    * [1., 0.94, 0.81][self.form.colour];
                let (pitch, gain) = if distant {
                    (
                        self.upper[i] + if i == 2 { 12 } else { 0 },
                        [0.69, 0.74, 0.42][i],
                    )
                } else {
                    (self.upper[i], 1.)
                };
                Strike::held(
                    pitch,
                    level * gain,
                    seconds * (6.21 + 0.73 * r.unit()),
                    pressure,
                )
            });
            let mut chord = Voicing {
                change: crate::instruments::Change::Chord,
                ties: [0; 3],
                chord: c,
                bass,
                upper,
                colour: self.form.colour,
                crest: self.passage.crest(bar, seconds),
                bloom: [if distant {
                    1.49
                } else {
                    [0.75, 1.0, 0.92, 1.06, 0.75, 0.71, 0.89, 1.03][(bar / 2) as usize]
                }; 3],
            };
            if self.bars == 0 {
                let (low, levels, rises) = [
                    (1., [1., 1., 1.], [1., 1., 1.]),
                    (0.83, [0.78, 0.91, 1.36], [1.79, 1.35, 0.56]),
                    (1.42, [1.39, 0.92, 0.67], [0.67, 1.3, 2.3]),
                    (1.13, [0.85, 1.39, 0.82], [1.63, 0.48, 1.12]),
                ][self.form.entry];
                chord.bass.level *= low;
                for (i, n) in chord.upper.iter_mut().enumerate() {
                    n.level *= levels[i];
                    chord.bloom[i] *= rises[i];
                }
            }
            self.set_handoff(key, bar, act, seconds, &mut chord);
            self.link(bar, act, seconds, &mut chord);
            events.harmony = Some(chord);
        }
        if let Some((s, v)) = self.resolution
            && step == s.at
        {
            self.sounding = v.upper.map(|n| n.pitch);
            events.harmony = Some(v);
        }
        if step == 0 {
            self.plan(key, bar, act, seconds);
            if act == Act::Opening && bar == 1 {
                self.head =
                    std::array::from_fn(|i| self.melody.at(i as u8).map_or(0, |n| n.pitch as u8));
            }
        }
        events.melody = self.melody.at(step);
        if let Some(n) = &mut events.melody {
            events.delay = self.melody.head(step).delay;
            let touch = self.melody.inflection(step);
            // A high sustained ribbon can mask the lower moving line.
            let register = 1. / (1. + (n.pitch - 66).max(0) as f32 * 0.027);
            n.level *= register * touch;
            n.velocity *= (touch * register.sqrt()).min(1.);
        }
        events.figure = self.reply.at(step).map(|(n, _)| (self.sound, n));
        if step == 15 {
            self.bars += 1;
        }
        events
    }
}

impl Neon {
    pub(crate) fn opening(&self) -> crate::material::Opening {
        let mut notes = crate::material::Opening::default();
        for bar in &self.passage.melody {
            notes.measure((0..16).filter_map(|step| bar.at(step).map(|(n, _)| (step, n.target))));
        }
        notes
    }
    pub(crate) fn describe(
        &self,
        step: u8,
        key: i32,
        events: &Events,
        out: &mut crate::trace::Slot,
    ) {
        let age = self.bars - u32::from(step == 15);
        let bar = age % 16;
        let act = Act::at(age);
        out.window(self.form.figure(bar, act));
        if step == 0 {
            for i in 0..8 {
                out.passage(i, self.form.harmony(key, i as u32 * 2, act), 2);
            }
        }
        out.movement(step, &self.map, self.moment);
        if self.head.iter().any(|p| *p > 0) {
            out.theme(
                step,
                2,
                match age % 48 {
                    1 => 1,
                    33 => 4,
                    _ => 0,
                },
                self.head,
            );
        }
        let h = &mut out.h;
        self.form.direction(bar).record(h);
        if let Some((s, _)) = self.resolution {
            h.held_from = s.from as f32;
            h.held_to = s.to as f32;
            h.held_at = (s.at + 1) as f32;
        }
        h.tone = self.form.colour as f32;
        h.mode = 3.;
        [h.held_a, h.held_b, h.held_c] = self.sounding.map(|note| note as f32);
        if age < 2 {
            h.entrance = 1. + self.form.entry as f32;
        }
        h.age = age as f32;
        h.key = key as f32;
        h.section = act as u8 as f32;
        h.phrase = bar as f32;
        h.harmony = self.melody.attacks as f32;
        for onset in 0..16 {
            if let Some(n) = self.melody.at(onset)
                && n.mark.across > 0
            {
                h.sync_row = 5.;
                h.sync_at = (onset + 1) as f32;
                h.sync_beat = n.mark.across as f32;
                break;
            }
        }
        h.figure_cell = self.window[0] as f32;
        h.figure_free = self.window[1] as f32;
        h.figure_limit = self.window[2] as f32;
        h.occupied_figure = self.reply.rests as f32;
        h.figure = self.reply.attacks as f32;
        h.sustain = bar.is_multiple_of(2) as u8 as f32;
        h.intensity = self.pressure(bar, act);
        h.transposed = (act == Act::Distance && bar < 12) as u8 as f32;
        out.inversion = self.passage.voicing[(bar / 2) as usize];
        if events.melody.is_some() {
            out.choices[0] = self.passage.melody[bar as usize].at(step).unwrap().1.on(5);
        }
        if let Some((_, rank)) = self.reply.at(step) {
            out.choices[1] = rank.on(6);
        }
        if (self.reply.attacks | self.reply.rests) & (1 << step) != 0 {
            let lead = self.melody.heard(step);
            lead.describe(h, lead.left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_question_keeps_three_chord_tones_its_attacks_and_its_rubato_on_return() {
        let mut rhythms = std::collections::BTreeSet::new();
        let mut palettes = std::collections::BTreeSet::new();
        let mut openings = std::collections::BTreeSet::new();
        let mix = Mix {
            neon: 1.,
            light: 0.57,
            bpm: 50.,
            energy: 0.37,
            variety: 0.54,
            ..Default::default()
        };
        for i in 1..=10000u32 {
            let key = 33 + (i % 12) as i32;
            let mut score = Neon::new(i.wrapping_mul(2654435761), key);
            let mut questions = [Vec::new(), Vec::new()];
            for (part, entry) in questions.iter_mut().enumerate() {
                // Carry the intervening suspensions through their real
                // resolutions before comparing the return with the opening.
                if part == 1 {
                    for step in 48u16..32 * 16 {
                        score.step((step % 16) as u8, key, mix);
                    }
                    assert_eq!(score.bars, 32);
                }
                for at in 0..48 {
                    let notes = score.step(at % 16, key, mix);
                    if let Some(solo) = notes.melody {
                        assert!(score.chord.contains(solo.pitch));
                        assert!(notes.delay > 0. && notes.delay < 0.10);
                        entry.push((
                            at,
                            solo.pitch,
                            notes.delay.to_bits(),
                            solo.mark,
                            solo.seconds.to_bits(),
                        ));
                    }
                }
            }
            assert_eq!(questions[0], questions[1]);
            assert_eq!(
                questions[0]
                    .iter()
                    .map(|x| x.1)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                3
            );
            let line = questions[0].iter().map(|x| (x.0, x.1)).collect::<Vec<_>>();
            rhythms.insert(line.iter().map(|x| x.0).collect::<Vec<_>>());
            palettes.insert(score.form.colour);
            openings.insert(line);
        }
        println!(
            "Neon. {} opening lines, {} rhythms, {} palettes in 10000 scores",
            openings.len(),
            rhythms.len(),
            palettes.len()
        );
        assert_eq!(palettes.len(), 3);
        assert!(rhythms.len() >= 18 && openings.len() > 650);
    }
    #[test]
    fn a_rising_question_can_answer_back_across_the_last_chord_change() {
        let mix = Mix {
            neon: 1.,
            light: 0.57,
            bpm: 50.,
            energy: 0.37,
            variety: 0.54,
            ..Default::default()
        };
        for (seed, expected) in [
            (1965791004, [(9, 72), (13, 70)]),
            (1788458060, [(5, 67), (10, 62)]),
            // A descending question and one that lands below its start
            // keep their original replies.
            (782357, [(4, 77), (11, 75)]),
            (3194661, [(4, 67), (11, 72)]),
        ] {
            let key = crate::score::Score::opening(seed).1;
            let mut score = Neon::new(seed, key);
            let mut reply = Vec::new();
            for bar in 0..47 {
                for step in 0..16 {
                    let events = score.step(step, key, mix);
                    if bar == 45
                        && let Some(note) = events.melody
                    {
                        assert!(events.figure.is_none());
                        assert!(score.chord.contains(note.pitch));
                        if !reply.is_empty() {
                            let left = (16 - step) as f32 * 0.3;
                            assert!(events.delay + note.seconds > left);
                            assert!(
                                score
                                    .form
                                    .harmony(key, 14, Act::Return)
                                    .contains(note.pitch)
                            );
                        }
                        reply.push((step, note.pitch));
                    }
                }
            }
            assert_eq!(reply, expected, "seed {seed}");
        }
    }

    #[test]
    fn one_soloist_takes_a_long_rest_then_returns_in_key() {
        for seed in 1..=64 {
            let key = 33 + (seed % 12) as i32;
            let mut score = Neon::new(337 * seed, key);
            let mut starts = [0; 3];
            for bar in 0..48 {
                for s in 0..16 {
                    let events = score.step(
                        s,
                        key,
                        Mix {
                            neon: 1.,
                            bpm: 50.,
                            ..Default::default()
                        },
                    );
                    if let Some(v) = events.harmony {
                        assert!((27..=38).contains(&v.bass.pitch));
                        assert!(v.upper.iter().all(|k| v.chord.contains(k.pitch)));
                    }
                    if let Some(n) = events.melody {
                        assert!(!(16..28).contains(&bar));
                        assert!(score.chord.contains(n.pitch));
                        assert!((57..=78).contains(&n.pitch));
                        starts[bar / 16] += 1;
                    }
                }
            }
            assert_eq!(starts[1], 2);
            assert!(starts[0] >= 11 && starts[2] >= 10);
            score.release();
            assert_eq!(score.bars, 0);
        }
    }

    #[test]
    fn the_figure_runs_under_whole_phrases_and_the_question_returns() {
        let profile = Mix {
            neon: 1.,
            bpm: 50.,
            ..Mix::default()
        };
        let mut combinations = std::collections::BTreeSet::new();
        let mut heard = [false; 3];
        for seed in 1..=256 {
            let key = 33 + (seed % 12) as i32;
            let mut score = Neon::new(seed, key);
            let mut question = Vec::new();
            let mut reprise = Vec::new();
            let mut contour = Vec::new();
            let mut prior: Option<i32> = None;
            let sound = score.sound;
            heard[Sound::ALL.iter().position(|s| *s == sound).unwrap()] = true;
            let mut shared = 0;
            let mut sustained = 0;
            let mut gate = 0.;
            let mut pitch = 0;
            let mut sync = 0;
            for bar in 0..48 {
                let mut solo = false;
                let mut figure = 0;
                for s in 0..16 {
                    let events = score.step(s, key, profile);
                    let now = (16 * bar + s as usize) as f32 * 0.3;
                    if s == 0 && now < gate {
                        assert!(score.chord.contains(pitch));
                    }
                    if let Some(n) = events.melody {
                        assert!(!(16..28).contains(&bar));
                        assert!(events.figure.is_none());
                        solo = true;
                        assert!(now + events.delay >= gate);
                        gate = now + events.delay + n.seconds;
                        pitch = n.pitch;
                        assert!(n.mark.units > 0 && n.seconds > 0.);
                        if n.mark.across > 0 {
                            sync += 1;
                            assert_eq!(n.mark.across, 13);
                            assert!([10, 11].contains(&s));
                            assert!(gate > now + 0.3 * (12 - s) as f32);
                            assert!(matches!(bar % 16, 5 | 10) && !(16..32).contains(&bar));
                        }
                        if bar == 1 {
                            question.push((s, n.pitch));
                        }
                        if bar == 33 {
                            reprise.push((s, n.pitch));
                        }
                    }
                    if let Some((p, n)) = events.figure {
                        assert_eq!(p, sound);
                        assert!(!(16..32).contains(&bar));
                        assert!(score.chord.contains(n.pitch));
                        assert!((52..=80).contains(&n.pitch));
                        assert!(n.seconds > 0. && n.seconds < 1.25);
                        if let Some(last) = prior {
                            assert!((n.pitch - last).abs() <= 9);
                        }
                        prior = Some(n.pitch);
                        if now < gate {
                            sustained += 1;
                        }
                        figure += 1;
                        if bar < 16 {
                            contour.push((bar, s, n.pitch));
                        }
                    }
                }
                shared += usize::from(solo && figure != 0);
                assert!(figure <= 4);
            }
            assert!(
                shared >= 5 && sustained > 0,
                "shared {shared} gates {sustained}"
            );
            assert!(sync <= 2);
            assert!(!question.is_empty());
            assert_eq!(question, reprise);
            assert!((17..=40).contains(&contour.len()));
            combinations.insert(contour);
            score.step(0, key, profile);
            assert_ne!(score.sound, sound);
        }
        assert!(heard.into_iter().all(|x| x));
        assert!(combinations.len() > 200);
    }

    /// The identical first bars exercise the whole engine, including
    /// channel and master filters. Only the arpeggio instrument changes.
    #[test]
    fn three_performers_with_the_same_ensemble() {
        use crate::{BLOCK, CONTROLS, Engine, Tone};
        use std::{fs, path::PathBuf};
        let mut params = [0.; CONTROLS];
        params[..17].copy_from_slice(&[
            3., 50., 0.37, 0.57, 0.88, 0.39, 0.61, 0.78, 0.72, 0., 0.74, 0.69, 0.78, 0.87, 0.57,
            0.78, 0.54,
        ]);
        params[CONTROLS - 1] = 45.;
        const FRAMES: usize = 48_000 * 26;
        const INTRO: usize = 48_000 * 144 / 10;
        let mut reference: Vec<Vec<f32>> = Vec::new();
        for (index, sound) in Sound::ALL.into_iter().enumerate() {
            let mut engine = Engine::new(48000., 782357, Tone::read(&params));
            engine.score.neon_for_comparison().sound = sound;
            let mut take = Vec::with_capacity(FRAMES * 2);
            for _ in 0..FRAMES / BLOCK {
                engine.render(BLOCK);
                for i in 0..BLOCK {
                    take.extend([engine.out[i], engine.out[BLOCK + i]]);
                }
            }
            assert_eq!(take.len(), FRAMES * 2);
            assert!(take.iter().all(|s| s.is_finite() && s.abs() < 0.89));
            assert!(
                take.as_chunks::<2>()
                    .0
                    .iter()
                    .any(|p| (p[0] - p[1]).abs() > 0.01)
            );
            if let Some(dir) = std::env::var_os("FORMA_FIGURE_DIR") {
                let bytes: Vec<u8> = take.iter().flat_map(|v| v.to_le_bytes()).collect();
                fs::write(
                    PathBuf::from(dir).join(format!("ensemble-{index}.raw")),
                    bytes,
                )
                .unwrap();
            }
            for other in &reference {
                assert!(take[..2 * INTRO] == other[..2 * INTRO]);
                let difference = take[2 * INTRO..]
                    .iter()
                    .zip(&other[2 * INTRO..])
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>();
                assert!(difference > 1.);
            }
            reference.push(take);
        }
    }

    #[test]
    fn changing_the_arpeggio_voice_does_not_rewrite_the_score() {
        let mut a = Neon::new(982, 43);
        let mut b = Neon::new(982, 43);
        a.sound = Sound::Harp;
        b.sound = Sound::Synth;
        let m = Mix {
            neon: 1.,
            bpm: 58.,
            ..Mix::default()
        };
        let mut compared = 0;
        for i in 0..(48 * 16) {
            let x = a.step((i % 16) as u8, 43, m);
            let y = b.step((i % 16) as u8, 43, m);
            assert_eq!(x.harmony.map(|v| v.upper), y.harmony.map(|v| v.upper));
            assert_eq!(x.melody, y.melody);
            match (x.figure, y.figure) {
                (Some((Sound::Harp, n)), Some((Sound::Synth, other))) => {
                    compared += 1;
                    assert_eq!(n, other)
                }
                (None, None) => {}
                _ => panic!("performer changed the notes"),
            }
        }
        assert!(compared > 16);
    }
}
