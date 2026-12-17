//! One score for an entire eight-bar period. Generate its rhythmic cell
//! and melodic contour once. A repetition retains its identity, while the
//! harmony, a passing step or a different cadence gives it a destination.
use crate::{
    direction::{Action, Decision, Place, Tree},
    harmony::{self, Chord, Scene, distance, in_register},
    score::Mix,
    synth::Random,
};

#[derive(Clone, Copy, Debug)]
pub struct Idea {
    pub map: crate::movement::Movement,
    pub theme: crate::recollection::Recollection,
    pub sung: [i32; 2],
    pub entrance: usize,
    sleeping: bool,
    home: usize,
    route: u8,
    degrees: [i32; 3],
    time: [u8; 3],
    shape: u8,
    path: [Decision; 2],
    settling: f32,
    pub palette: usize,
}
impl Idea {
    pub fn new(r: &mut Random, scene: Scene) -> Self {
        let mut colour = *r;
        let entrance = (colour.next() >> 8 & 3) as usize;
        let home = if scene == Scene::Still {
            r.choose(&[0, 0, 0, 5, 5])
        } else {
            0
        };
        let start = r.choose(&[2, 4, 4, 4, 7]);
        let span = if start == 7 { -3 } else { r.choose(&[2, 3]) };
        let arch = start + span;
        let finish = arch
            + if span < 0 {
                r.choose(&[-2, 1])
            } else {
                r.choose(&[-2, 1, 1])
            };
        let enter = r.choose(&[1, 2, 2, 3]);
        let next = enter + r.choose(&[3, 4, 4]);
        Self {
            home,
            entrance,
            theme: Default::default(),
            sung: [0; 2],
            map: crate::movement::Movement::quiet(scene == Scene::Sleep, false, 0),
            sleeping: scene == Scene::Sleep,
            shape: r.choose(&[0, 1, 2, 3, 4]),
            path: [Decision::default(); 2],
            settling: 0.,
            palette: r.choose(&[0, 1, 2, 3]),
            route: r.choose(&[0, 1, 2, 3, 4, 5]),
            degrees: [start, arch, finish],
            time: [enter, next, next + r.choose(&[3, 4, 5])],
        }
    }
    pub fn hear(&mut self, pitch: i32) {
        self.sung = [pitch, self.sung[0]];
    }
    pub(crate) fn signature(self, key: i32, enabled: u8) -> u32 {
        let first = Chord::new(
            key,
            self.home,
            (self.home + self.route as usize).is_multiple_of(2),
        );
        crate::launch::pack([
            self.home as u8,
            self.entrance as u8,
            if self.sleeping {
                self.palette as u8
            } else {
                crate::arrangement::Arrangement::singer(enabled, self.palette)
                    .map_or(0, |p| p as u8 + 1)
            },
            (first.color % 12) as u8,
            (first.bass % 12) as u8,
            self.route,
            self.time[0],
            self.shape,
        ])
    }
    pub fn evolve(&mut self, r: &mut Random) {
        self.palette = (self.palette + r.choose(&[1, 2, 3])) % 4;
        self.route = (self.route + r.choose(&[1, 2, 3, 4, 5])) % 6;
        // Answer the previous phrase on the same scale. Keep its span, or
        // invert it, and let the cadence become the next point of departure.
        let [a, b, c] = self.degrees;
        let x = c.clamp(1, 7);
        let span = (b - a).abs().clamp(2, 4);
        let y = if x > 5 || x >= 3 && r.unit() < 0.41 {
            x - span
        } else {
            x + span
        };
        self.degrees = [x, y, (y + r.choose(&[-3, -1, 1, 2])).clamp(-1, 9)];
        self.shape = (self.shape + r.choose(&[1, 2, 3])) % 5;
        let p = r.choose(&[1, 2, 3, 4]);
        let q = p + r.choose(&[3, 4, 5]);
        self.time = [p, q, (q + r.choose(&[3, 4, 5])).min(13)];
    }
    pub fn plan(&mut self, r: &mut Random, tree: &mut Tree, section: usize, m: Mix) {
        use Place::*;
        let form = [
            [Opening, Develop],
            [Develop, Develop],
            [Contrast, Contrast],
            [Reprise, Close],
        ];
        self.path = form[section].map(|place| tree.choose(place, m, r));
        self.settling = m.settled;
        if section == 0 {
            self.theme = Default::default();
            self.map = crate::movement::Movement::quiet(self.sleeping, m.settled > 0.5, self.shape);
        }
    }
    fn degree(&self, key: i32, d: i32) -> i32 {
        const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
        let mode = self.home as i32;
        let root = in_register(key + SCALE[self.home], 51);
        root + 12 * (d + mode).div_euclid(7) + SCALE[(d + mode).rem_euclid(7) as usize]
            - SCALE[self.home]
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Gesture {
    pub decision: crate::trace::Rank,
    pub reprise: bool,
    pub when: u8,
    pub pitch: i32,
    pub strength: f32,
    pub value: crate::rhythm::Value,
    pub reply: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub chord: Chord,
    pub next: Chord,
    pub palette: usize,
    pub line: [Gesture; 5],
    pub quote: bool,
    pub energy: f32,
    pub hold: bool,
    pub direction: Decision,
}
#[derive(Clone)]
pub struct Phrase {
    pub bars: [Bar; 8],
}

struct Composer {
    idea: Idea,
    scene: Scene,
    key: i32,
    section: usize,
    sung: [i32; 2],
    hook: [Gesture; 3],
    quoted: bool,
}
impl Composer {
    // Good landing notes depend on the surrounding phrase. Repeating a
    // pitch in rhythm is allowed, and a closing guide can resolve by step.
    fn land(&self, chord: Chord, want: i32, finish: bool, linked: bool) -> crate::trace::Rank {
        let [prev, prior] = self.sung;
        let low = if self.scene == Scene::Sleep { 53 } else { 56 };
        use crate::decision::Rule;
        // Only the final cadence before the return can use a remembered
        // destination. This is a target, not a promise to sound a note.
        let landing = if finish && self.section == 2 {
            self.idea.theme.first()
        } else {
            0
        };
        // Close touches answer by step. After a written rest the
        // same note can return, without an obligatory seesaw.
        let (repeat, leap) = if linked { (20, 7) } else { (0, 0) };
        let mut choice = crate::trace::Rank::search(
            if finish { Rule::Cadence } else { Rule::Phrase },
            low..=low + 19,
            want,
            prev,
        )
        .select(chord, Default::default(), |p| {
            let jump = if prev == 0 { 0 } else { (prev - p).abs() };
            let arrival = distance(p, chord.bass) == 0 || distance(p, chord.guide) == 0;
            let cost = if finish && !arrival { 19 } else { 0 };
            (want - p).abs() * 5
                + repeat * i32::from(p == prev)
                + leap * (jump - 4).max(0)
                + jump
                + (jump - 6).max(0) * 18
                + crate::line::exit(p, landing)
                + 15 * i32::from(p == landing)
                + 26 * i32::from(p == prev && p == prior)
                + cost
                + if p == prev && want != prev {
                    if self.scene == Scene::Still && !finish {
                        14
                    } else {
                        5
                    }
                } else {
                    0
                }
        });
        choice.prior = prior as f32;
        choice.repeat = repeat as f32;
        choice.weight = leap as f32;
        choice.landing = landing as f32;
        choice.remaining = (crate::line::exit(choice.note(), landing)
            + 15 * i32::from(landing == choice.note())) as f32;
        choice
    }
    fn melody(&mut self, i: usize, c: Chord, next: Chord, previous: Gesture) -> [Gesture; 5] {
        let mut notes = [Gesture::default(); 5];
        let idea = self.idea;
        let [a, b, d] = idea.degrees;
        let [p, q, r] = idea.time;
        let quiet = self.scene == Scene::Sleep;
        let direction = idea.path[i / 4].action;
        use Action::*;
        let local = i % 4;
        let closing = i == 7;
        let reprise = i == 4 && matches!(direction, State | Return) && !quiet;
        let shape = idea.shape as usize;
        let shift = (idea.route as usize + self.section + shape + i / 4) % 5;
        let mut count = 0;
        let mut add = |time: u8, degree: i32, weight: f32, units: u8, echo: bool| {
            let pitch = idea.degree(self.key, degree);
            notes[count] = Gesture {
                decision: Default::default(),
                reprise: false,
                when: time,
                pitch,
                strength: weight,
                value: crate::rhythm::Value::new(units, crate::rhythm::Art::Line),
                reply: echo,
            };
            count += 1;
        };
        if quiet {
            // Separate pulses by entire bars, not equally spaced subdivisions.
            // The keyboard recedes over the session even if the clock is off.
            let mask: u8 = match direction {
                Space => [1, 4, 8, 4, 1][shift],
                Answer => [5, 10, 9, 6, 5][shift],
                _ => [5, 9, 4, 10, 1][shift],
            };
            let mask = if self.section == 0 && i < 4 && idea.settling < 0.5 {
                // Keep whole bars between the first isolated piano note
                // and its answer. Never add another key to the phrase.
                match idea.entrance {
                    2 => 0b0100,
                    3 => 0b0001,
                    _ => mask,
                }
            } else {
                mask
            };
            let last = (7 - mask.leading_zeros()) as usize;
            let leave = idea.settling > 0.5 && (direction == Space || local != last);
            if mask & (1 << local) != 0 && !leave {
                let t = if i == 0 && self.section == 0 && idea.entrance == 3 {
                    p + 1
                } else {
                    [p + 3, q + 1, r, 14 - q, (p + 2 * q).min(13)][(shift + local) % 5]
                };
                let target = if closing {
                    0
                } else {
                    [a, d, b, d - 1][(local + shift) % 4]
                };
                add(
                    t,
                    target,
                    0.49 + 0.08 * (1. - idea.settling),
                    if idea.settling > 0.5 || shift == 2 {
                        32
                    } else {
                        24
                    },
                    local > 0,
                );
            }
        } else if closing {
            add(
                (p + shift as u8).min(10),
                if self.section.is_multiple_of(2) { 2 } else { 7 },
                0.65,
                24,
                true,
            );
        } else {
            // The first three scale positions are a single question.
            // Answer its final interval rather than starting a new roll
            // at each bar line. The eight held chords set its boundaries.
            use crate::movement::Role;
            let role = idea.map.at((self.section * 8 + i) as u32).role;
            let breathe = direction == Space || role == Role::Space;
            let high = role == Role::Rise || direction == Lift;
            let wind = idea.palette == 1;
            let late = idea.palette == 2 && shape % 2 == 1;
            let near = if b > a { -1 } else { 1 };
            let (head, arc, tail) = match direction {
                Lift => (a + 1, b + 1, d + 2),
                Answer => (d, b + near, a),
                _ => (a, b, d),
            };
            let pace = if wind {
                r
            } else if late {
                q + 1
            } else {
                q
            };
            let release = (r + u8::from(late)).min(14);
            // The answer moves closer on a rise and lingers after a turn.
            let span = q - p;
            let second = if wind {
                q.min(7)
            } else if high {
                p
            } else if direction == Answer {
                q + 1
            } else {
                p + 2
            };
            match (breathe, local) {
                (true, 0) => add(q, head, 0.66, 24, false),
                (true, 2) if shift != 2 => add(r.min(11), tail, 0.58, 24, true),
                (true, _) => {}
                (_, 0) => {
                    add(p, head, 0.78, 20, false);
                    // Inverting the contour can collapse the two
                    // opening degrees. Preserve a turn into the tail.
                    let bend = if arc == head { b } else { arc };
                    add(pace, bend, 0.69, 20, false);
                    if !wind && (high || matches!(shape, 0 | 4) && direction != Answer) {
                        add(release, tail, 0.79, 16, true);
                    }
                }
                (_, 1) => {
                    let last = if high && !wind { b + near } else { tail };
                    add(second, last, 0.72, 22, true);
                    if shape == 1 && !wind && !high && !self.quoted {
                        add((r + 1).min(13), a, 0.54, 12, true)
                    }
                }
                (_, 2) => {
                    // Keep the first call intact after a prelude. Later
                    // echoes can compress or stretch its first interval.
                    let start = if i == 6 && self.section == 3 { d } else { head };
                    let (enter, leave) = if wind || self.sung[0] == 0 {
                        (p, if wind { r } else { pace })
                    } else if high {
                        (p, p + (span / 2).max(2))
                    } else if direction == Answer || self.section == 3 {
                        (q, (q + span + 2).min(14))
                    } else {
                        (p + 1, pace + 2)
                    };
                    add(enter, start, 0.69, 20, false);
                    if !wind || high {
                        let finish = if i == 6 {
                            a + near
                        } else if high {
                            tail + near
                        } else {
                            b
                        };
                        let finish = if finish == start {
                            start + near
                        } else {
                            finish
                        };
                        add(leave, finish, 0.57, 18, true);
                    }
                }
                _ => {}
            }
        }
        if count == 0 {
            return notes;
        }
        let mut quoting = false;
        if self.section == 3
            && i < 4
            && !self.quoted
            && let Some(n) = idea.theme.quote(c, quiet, &mut notes)
        {
            self.quoted = true;
            quoting = true;
            count = n;
        }
        if reprise {
            for (a, b) in notes[..count].iter_mut().zip(self.hook) {
                if b.pitch != 0 && c.contains(b.pitch) && a.when == b.when {
                    a.pitch = b.pitch;
                }
            }
        }
        if count > 1 {
            let path = crate::line::plan(
                c,
                56..=75,
                self.sung[0],
                crate::line::Start::Voice,
                notes.map(|g| g.pitch as u8),
                Default::default(),
            );
            for (i, n) in notes[..count].iter_mut().enumerate() {
                n.decision = path[i];
                n.pitch = path[i].note();
                n.reprise = reprise
                    && i < self.hook.len()
                    && n.when == self.hook[i].when
                    && n.pitch == self.hook[i].pitch;
            }
        } else if !(quiet && quoting) {
            let n = &mut notes[0];
            let linked = quiet
                && previous.pitch != 0
                && previous.pitch == self.sung[0]
                && 2 * (16 + n.when - previous.when) <= previous.value.units + 4;
            n.decision = self.land(c, n.pitch, closing, linked);
            n.pitch = n.decision.note();
            n.reprise = reprise && n.when == self.hook[0].when && n.pitch == self.hook[0].pitch;
        }
        use crate::rhythm::{Art, Value, fit};
        // In a rising phrase, let one light touch grow over the beat.
        // The closing note releases into silence. Long sleeping phrases
        // never borrow the metric accent of the club score.
        let mut crossed = false;
        let k = count - 1;
        for index in 0..count {
            let mut note = notes[index];
            let at = note.when;
            let room = if index < k {
                notes[index + 1].when - at
            } else if i < 7 && next.contains(note.pitch) {
                if quiet { 16 } else { 18 - at }
            } else {
                16 - at
            };
            let width = if !quiet && index < k {
                // Hold until the next picked string, even on an odd
                // subdivision, or lift on a written breath.
                note.value.units.min(room * 2)
            } else {
                fit(note.value.units, room * 2)
            };
            let next_beat = (at / 4 + 1) * 4;
            let sync = !quiet
                && local == 0
                && matches!(direction, Lift | Answer)
                && !crossed
                && at % 4 >= 2
                && next_beat < 16
                && room > next_beat - at;
            note.value = if sync {
                crossed = true;
                note.strength = (note.strength * 1.05).min(0.92);
                Value::sync(at, width.max(fit(8, room * 2)))
            } else {
                Value::new(width, if index == k { Art::Landing } else { Art::Line })
            };
            notes[index] = note;
        }
        if i == 0 {
            self.hook.copy_from_slice(&notes[..3]);
        }
        for n in &notes[..count] {
            self.sung = [n.pitch, self.sung[0]];
        }
        notes
    }
}

impl Phrase {
    pub fn write(
        idea: Idea,
        scene: Scene,
        key: i32,
        section: usize,
        old: Option<Bar>,
        prelude: u32,
    ) -> Self {
        let progression =
            harmony::sentence(scene, key, idea.home, idea.route, idea.path, idea.settling);
        let mut author = Composer {
            idea,
            scene,
            key,
            section,
            sung: idea.sung,
            hook: [Gesture::default(); 3],
            quoted: false,
        };
        // The nocturne writes at most one key in each bar.
        let mut previous = old.map(|b| b.line[0]).unwrap_or_default();
        let mut bars = std::array::from_fn(|i| {
            let chord = progression[i];
            let next = progression[(i + 1) % 8];
            let hold = if i > 0 {
                progression[i - 1] == chord
            } else {
                old.is_some_and(|b| b.chord == chord)
            };
            let heard = author.quoted;
            // Silent introductory bars cannot set an interval, reserve a
            // chord tone against a singer, or become a later quotation.
            let line = if i < prelude as usize {
                [Gesture::default(); 5]
            } else {
                author.melody(i, chord, next, previous)
            };
            previous = line[0];
            let energy =
                [0.85, 0.73, 0.81, 0.58, 0.94, 1., 0.91, 0.62][i] * [0.91, 1., 0.74, 0.93][section];
            Bar {
                chord,
                next,
                line,
                quote: author.quoted && !heard,
                energy: energy
                    * idea.path[i / 4].dynamics()
                    * (0.90 + 0.29 * idea.map.at((section * 8 + i) as u32).pressure),
                direction: idea.path[i / 4],
                palette: idea.palette,
                hold,
            }
        });
        // A common tone may cross the bar, but the player still has
        // to lift before the next written attack of the same hand.
        for i in 1..8 {
            let next = bars[i].line[0];
            if next.pitch != 0
                && let Some(last) = bars[i - 1].line.iter_mut().rfind(|g| g.pitch != 0)
            {
                let room = (16 + next.when - last.when) * 2;
                if last.value.units > room {
                    last.value.units = crate::rhythm::fit(last.value.units, room);
                }
            }
        }
        Self { bars }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harmony::bit;

    #[test]
    fn every_part_belongs_to_the_same_harmonic_and_rhythmic_plan() {
        for scene in [Scene::Still, Scene::Sleep] {
            for seed in 1..=128 {
                let mut r = Random::new(seed * 1492);
                let key = r.choose(&[34, 36, 38, 39, 41, 43]);
                let mut idea = Idea::new(&mut r, scene);
                let mut tree = Tree::default();
                let mut previous = None;
                for section in 0..4 {
                    idea.plan(
                        &mut r,
                        &mut tree,
                        section,
                        Mix {
                            sleep: (scene == Scene::Sleep) as u8 as f32,
                            energy: 0.4,
                            variety: 0.6,
                            ..Default::default()
                        },
                    );
                    let phrase = Phrase::write(idea, scene, key, section, previous, 0);
                    let sleeping = scene == Scene::Sleep;
                    for (i, bar) in phrase.bars.iter().enumerate() {
                        let at = (section * 8 + i) as u8;
                        if at
                            >= crate::arrangement::Arrangement::prelude(scene, idea.entrance) as u8
                        {
                            idea.theme.listen(at, sleeping, bar.line);
                            for n in bar.line.iter().filter(|n| n.pitch > 0) {
                                idea.hear(n.pitch);
                            }
                        }
                    }
                    let count = phrase
                        .bars
                        .iter()
                        .flat_map(|b| b.line)
                        .filter(|n| n.pitch > 0)
                        .count();
                    if scene == Scene::Sleep {
                        assert!((1..=4).contains(&count));
                    } else {
                        assert!((2..=13).contains(&count));
                    }
                    for (i, bar) in phrase.bars.iter().enumerate() {
                        let chord = bar.chord;
                        // The sounding voicing depends on the seats and the
                        // performed gates. It is checked in score::tests.
                        let n = bar.line.iter().take_while(|e| e.pitch != 0).count();
                        assert!(bar.line[..n].iter().filter(|g| g.value.across > 0).count() <= 1);
                        if scene == Scene::Sleep {
                            assert!(n <= 1);
                        }
                        if bar.direction.action == Action::Space && i % 4 == 1 {
                            assert_eq!(n, 0);
                        }
                        for (j, event) in bar.line[..n].iter().enumerate() {
                            assert!(event.when < 15);
                            let value = event.value;
                            assert!(value.units > 0);
                            if j + 1 < n {
                                assert!(event.when * 2 + value.units <= bar.line[j + 1].when * 2);
                            }
                            if event.when * 2 + value.units > 32 {
                                assert!(i < 7 && bar.next.contains(event.pitch));
                            }
                            if value.across > 0 {
                                assert!(
                                    scene == Scene::Still
                                        && i % 4 == 0
                                        && matches!(
                                            bar.direction.action,
                                            Action::Lift | Action::Answer
                                        )
                                );
                                assert!(
                                    event.when % 4 >= 2 && (value.across - 1).is_multiple_of(4)
                                );
                                let elapsed = value.play(event.when, 1., 0., 0.96).seconds;
                                assert!(elapsed > (value.across - 1 - event.when) as f32 * 0.25);
                            }
                            if j > 0 {
                                assert!(event.when > bar.line[j - 1].when);
                            }
                            assert!(chord.contains(event.pitch));
                        }
                        if i == 4
                            && matches!(bar.direction.action, Action::State | Action::Return)
                            && scene == Scene::Still
                        {
                            for n in bar.line.iter().filter(|n| n.reprise) {
                                assert!(
                                    phrase.bars[0]
                                        .line
                                        .iter()
                                        .any(|x| x.pitch == n.pitch && x.when == n.when)
                                );
                            }
                        }
                        if i < 7 {
                            assert_eq!(bar.next.mask, phrase.bars[i + 1].chord.mask);
                        }
                        if scene == Scene::Sleep {
                            assert!(bar.chord.contains(key));
                        }
                    }
                    let resolution = &phrase.bars[7];
                    assert_eq!(
                        bit(resolution.chord.bass),
                        bit(key + if idea.home == 5 { 9 } else { 0 })
                    );
                    if scene == Scene::Still {
                        assert!(resolution.line[0].pitch > 0);
                    }
                    previous = Some(*resolution);
                }
            }
        }
    }
    #[test]
    fn phrasing_and_late_sleep_across_many_sessions() {
        use std::collections::BTreeSet;
        for scene in [Scene::Still, Scene::Sleep] {
            let quiet = scene == Scene::Sleep;
            let mut routes = BTreeSet::new();
            let mut rhythm = BTreeSet::new();
            let mut audible = BTreeSet::new();
            let mut early = 0;
            let mut late = 0;
            let mut textures = [0; 4];
            for index in 1..=2048 {
                let mut r = Random::new(0x9e3779b9u32.wrapping_mul(index));
                let key = r.choose(&[34, 36, 38, 39, 41, 43]);
                let mut theme = Idea::new(&mut r, scene);
                let mut tree = Tree::default();
                let mut pitches = Vec::new();
                let mut attacks = Vec::new();
                let mut chords = Vec::new();
                let mut previous = None;
                let palette = theme.palette;
                textures[palette] += 1;
                for cycle in 0..2 {
                    if cycle == 1 {
                        theme.evolve(&mut r);
                        assert_ne!(theme.palette, palette);
                    }
                    for section in 0..4 {
                        let m = Mix {
                            sleep: if quiet { 1. } else { 0. },
                            energy: if quiet { 0.21 } else { 0.38 },
                            variety: if quiet { 0.32 } else { 0.48 },
                            settled: cycle as f32 * 0.91,
                            ..Mix::default()
                        };
                        theme.plan(&mut r, &mut tree, section, m);
                        let phrase = Phrase::write(theme, scene, key, section, previous, 0);
                        previous = Some(phrase.bars[7]);
                        for (i, bar) in phrase.bars.iter().enumerate() {
                            if quiet {
                                assert_ne!(bar.direction.action, Action::Lift);
                                if cycle == 1 {
                                    assert_ne!(bar.direction.action, Action::Answer);
                                }
                            }
                            if cycle == 0 {
                                chords.push((bar.chord.bass - key, bar.chord.mask));
                            }
                            if section == 0 && i < if quiet { 8 } else { 2 } {
                                continue;
                            }
                            theme.theme.listen((section * 8 + i) as u8, quiet, bar.line);
                            for n in bar.line.iter().filter(|n| n.pitch > 0) {
                                theme.hear(n.pitch);
                                if cycle == 0 {
                                    early += 1;
                                    attacks.push(section * 128 + i * 16 + n.when as usize);
                                    pitches.push(n.pitch - key);
                                } else {
                                    late += 1;
                                }
                            }
                        }
                    }
                }
                audible.insert((attacks.clone(), pitches));
                rhythm.insert(attacks);
                routes.insert(chords);
            }
            println!(
                "{scene:?}, 2048 first movements, {} note sequences relative to key, {} onset grids, {} chord routes, palettes {textures:?}, {early} attacks, {late} late",
                audible.len(),
                rhythm.len(),
                routes.len()
            );
            assert!(textures.iter().all(|x| *x > 300));
            assert!(audible.len() > 1200 && rhythm.len() > 500 && routes.len() > 12);
            if quiet {
                assert!(late * 2 < early);
            }
        }
    }

    #[test]
    fn score_example() {
        for scene in [Scene::Still, Scene::Sleep] {
            let mut r = Random::new(782357);
            let key = r.choose(&[34, 36, 38, 39, 41, 43]);
            let idea = Idea::new(&mut r, scene);
            let phrase = Phrase::write(idea, scene, key, 0, None, 0);
            println!(
                "{scene:?} key {key} contour {:?} rhythm {:?}",
                idea.degrees, idea.time
            );
            for (i, b) in phrase.bars.iter().enumerate() {
                println!(
                    "{}: {} {:?}",
                    i + 1,
                    b.chord.bass,
                    b.line.map(|n| (n.pitch, n.when)),
                );
                assert_eq!(b.hold, i > 0 && phrase.bars[i - 1].chord == b.chord);
            }
        }
    }
}
