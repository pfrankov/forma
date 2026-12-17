//! Musical material survives for the whole record. The small mutations
//! below refer to positions within a phrase, never a new roll per note.
use super::{Chord, Style, in_register, program::Program};
use crate::{
    direction::{Action, Decision, Place},
    harmony::bit,
    movement::{Moment, Movement, Role},
    synth::Random,
};

pub(super) fn pattern(positions: &[u8]) -> u16 {
    positions.iter().fold(0, |m, s| m | (1 << s))
}

#[derive(Clone, Copy)]
pub struct Track {
    pub(super) material: crate::material::Material,
    pub cell_masks: [u16; 2],
    pub phrase_masks: [u16; 2],
    pub sequence_masks: [u16; 2],
    pub bass_pickups: u16,
    pub style: Style,
    pub map: Movement,
    pub moment: Moment,
    pub program: Program,
    pub(super) development: crate::development::Development,
    pub reply_pitch: i32,
    pub grip: [i32; 3],
    pub key: i32,
    pub age: u32,
    pub(super) voice: usize,
    pub(super) reply: u8,
    pub(super) drum: usize,
    pub(super) low: usize,
    pub(super) path: [Decision; 2],
    pub(super) phrase: [super::arrangement::Line; 4],
    pub(super) parts: [super::development::Bar; 4],
    pub(super) octave: bool,
    pub heat: f32,
    pub sway: f32,
    pub grit: f32,
    pub swing: f32,
    pub bass: u16,
    pub keys: u16,
    pub written: u16,
    pub shape: f32,
    finger: u8,
    foot: u8,
    route: u8,
    turn: u8,
    pub(super) phase: f32,
    pub(super) subject: super::subject::Subject,
}

impl Track {
    pub fn new(style: Style, key: i32, r: &mut Random, program: Program, map: Movement) -> Self {
        let (heat, swing) = match style {
            Style::Minimal => (0.06, [0.041, 0.074, 0.116, 0.088][program.kit as usize]),
            Style::Dub => (0.38, 0.057),
            Style::Deep => (0.57, 0.158),
            Style::House => (0.82, super::house::Feel::of(program.rhythm).swing()),
        };
        Self {
            style,
            program,
            development: Default::default(),
            parts: Default::default(),
            map,
            moment: map.at(0),
            key,
            age: 0,
            voice: program.role(),
            reply: 0,
            drum: program.kit as usize,
            low: if style == Style::House {
                super::house::Feel::of(program.rhythm).low(program.motif)
            } else {
                (program.motif as usize + program.rhythm as usize) % 3
            },
            path: Default::default(),
            phrase: Default::default(),
            octave: false,
            heat,
            // The hand can lean behind the beat without moving a
            // sixteenth by another twenty milliseconds before its attack.
            swing: 0.30 * swing + 0.004 * r.signed(),
            grit: 0.66 + 0.21 * r.signed(),
            sway: 0.28 * r.signed(),
            shape: 0.,
            finger: program.rhythm % 4,
            reply_pitch: 0,
            grip: [0; 3],
            foot: program.rhythm / 4,
            route: (r.next() % 4) as u8,
            turn: (r.next() % 3) as u8,
            phase: r.unit() * std::f32::consts::TAU,
            subject: super::subject::Subject::compose(style, key, program),
            material: Default::default(),
            cell_masks: [0; 2],
            phrase_masks: [0; 2],
            sequence_masks: [0; 2],
            bass_pickups: 0,
            bass: 0,
            keys: 0,
            written: 0,
        }
    }
    pub(super) fn line(&self) -> super::arrangement::Line {
        self.phrase[self.age as usize % 4]
    }
    pub(super) fn reduced(&self) -> bool {
        self.material(self.age) == 3 && self.age % 8 < 4
            || self.direction().action == crate::direction::Action::Space
    }
    pub fn material(&self, age: u32) -> u32 {
        let m = self.map.at(age);
        if m.at < 8 {
            return self.program.entry(age);
        }
        match m.role {
            Role::Crest | Role::Rise => 2,
            Role::Space => 3,
            Role::Response | Role::Close | Role::Suspend => 1,
            _ => 0,
        }
    }
    pub(super) fn destinations(&self, age: u32) -> [Place; 2] {
        use Place::*;
        let pair = match self.material(age) {
            0 if age == 0 => [Opening, Develop],
            0 => [Reprise, Develop],
            1 => [Develop, Close],
            2 => [Develop, Contrast],
            _ => [Contrast, Reprise],
        };
        // A return here has an actual source in the first phrase.
        std::array::from_fn(|k| {
            let moment = self.map.at(age / 8 * 8 + 4 * k as u32);
            if moment.at < 8 {
                return pair[k];
            }
            match moment.role {
                Role::Recall if moment.offset < 4 => Reprise,
                Role::Crest | Role::Rise | Role::Response => Develop,
                Role::Suspend | Role::Space => Contrast,
                Role::Close => Close,
                _ => pair[k],
            }
        })
    }
    pub fn direction(&self) -> Decision {
        self.path[(self.age % 8 / 4) as usize]
    }
    pub fn arrange(&mut self, variety: f32, blending: bool) {
        let bar = self.age;
        self.moment = self.map.at(bar);
        if self.development.extended() && !blending {
            self.shape = self.moment.pressure;
            return;
        }
        let turn = bar % 8;
        // Eight-bar answer, breakdown and a reprise. In the reprise
        // move one accent and brighten the return instead of adding parts.
        let part = self.material(bar);
        let breathe = (self.phase + 0.37 * bar as f32).sin();
        self.shape = ([0.36, 0.65, 0.74, 0.39][part as usize]
            + 0.19 * breathe
            + [0., 0.05, 0.11, -0.02, 0.04, 0.12, 0.18, -0.11][turn as usize])
            .clamp(0.08, 1.);
        let answer = turn % 2 == 1;
        let swing = part == 3 || turn >= 4 && variety > 0.39 || part == 1 && variety > 0.71;
        let path = self.direction();
        let action = path.action;
        self.shape = (self.shape
            + match action {
                Action::Lift => 0.18,
                Action::Space => {
                    if blending {
                        -0.10
                    } else {
                        -0.27
                    }
                }
                Action::Answer => 0.065,
                _ => 0.,
            })
        .clamp(0.05, 1.);
        self.shape = (self.shape * 0.58 + self.moment.pressure * 0.45).clamp(0.10, 1.);
        let group = self.foot as usize;
        let finger = self.finger as usize;
        // Leave holes between the front of the kick and the low pickup.
        let (low, high): (&[u8], &[u8]) = match self.style {
            Style::Minimal => (
                [
                    &[2, 6, 11, 14][..],
                    &[2, 7, 10],
                    &[3, 6, 10, 14],
                    &[2, 5, 10, 15],
                ][group],
                [
                    &[3, 5, 8, 11, 13][..],
                    &[1, 4, 7, 10, 13],
                    &[2, 5, 7, 11, 14],
                    &[1, 3, 6, 9, 13],
                ][finger],
            ),
            Style::Dub => (
                [
                    &[2, 6, 10, 14][..],
                    &[1, 6, 10, 14],
                    &[2, 6, 9, 14],
                    &[2, 7, 10, 13],
                ][group],
                [&[3, 10][..], &[2, 9], &[5, 11], &[3, 9]][finger],
            ),
            Style::Deep => (
                [
                    &[2, 6, 9, 14][..],
                    &[2, 7, 10, 13],
                    &[1, 6, 10, 14],
                    &[2, 5, 10, 14],
                ][group],
                [&[0, 7, 11][..], &[1, 6, 12], &[2, 7, 10], &[0, 6, 11]][finger],
            ),
            Style::House => self.house_feel().call(finger),
        };
        self.keys = pattern(high);
        self.bass = pattern(low);
        let setup = self.registration();
        match (self.style, setup) {
            (Style::Minimal, 1) => {
                self.keys = pattern(&[[3, 7, 12], [1, 5, 10], [2, 9, 13], [1, 6, 11]][finger]);
                self.bass = pattern(&[[2, 6, 14], [2, 7, 11], [2, 6, 10], [3, 6, 14]][group]);
            }
            (Style::Minimal, 2) => {
                self.keys =
                    pattern(&[[2, 4, 7, 10], [1, 6, 9, 13], [3, 6, 7, 14], [1, 5, 8, 10]][finger]);
            }
            (Style::Dub, 0) => {
                self.bass = pattern(&[[2, 6, 10], [1, 6, 11], [2, 7, 10], [2, 6, 14]][group]);
                self.keys = pattern(&[[3, 11], [2, 10], [5, 13], [3, 9]][finger]);
            }
            (Style::Deep, 1) => self.keys = pattern(&[[0, 10], [1, 9], [3, 10], [2, 7]][finger]),
            _ => {}
        }
        self.voicing_rhythm();
        self.cell_masks = [self.bass, self.keys];
        let mut anchor = [0; 3];
        let mut head = self.keys;
        for slot in &mut anchor {
            *slot = head.trailing_zeros().min(15) as u8;
            head &= head.wrapping_sub(1);
        }
        if answer {
            self.bass &= 0x0fff;
            self.bass |= if turn == 7 {
                0
            } else if swing {
                1 << 15
            } else {
                1 << 14
            };
            match self.style {
                Style::Minimal => {
                    if turn == 3 || turn == 7 {
                        self.keys &= 0x0fff;
                    } else if swing {
                        self.keys = (self.keys & 0x0fff) | (1 << 14);
                    }
                }
                Style::Dub => {
                    self.keys = 1 << anchor[0];
                    if turn == 5 || swing && turn == 1 {
                        self.keys |= 1 << 14;
                    }
                }
                Style::Deep => {
                    self.keys = if swing {
                        pattern(&[3, 10])
                    } else {
                        pattern(&[3, 12])
                    }
                }
                Style::House => self.keys = self.house_feel().answer(finger, false),
            }
        }
        if part == 3 && turn < 4 && !blending {
            self.keys = if answer { 0 } else { self.keys & 0x007f };
            if turn < 2 {
                self.bass &= 0x0fcf;
            }
        }
        if turn == 7 {
            self.keys &= 0x07ff;
            self.bass &= 0x07ff;
        }
        if swing && turn == 6 && self.style == Style::Dub {
            self.keys |= 1 << 14;
        }
        // One response belongs to each eight, with a different register
        // and a longer last syllable in the second half of the record.
        if variety > 0.16 && !blending && !(part == 3 && turn < 4) {
            let turn_around = bar / 8 % 3;
            if turn == 3 || turn == 5 && part == 2 {
                match self.style {
                    Style::Minimal => {
                        self.keys = match (turn_around + self.turn as u32) % 3 {
                            0 => pattern(&[anchor[0], anchor[1], 10, 13]),
                            1 => pattern(&[anchor[0], 6, 9, 12]),
                            _ => pattern(&[anchor[0], anchor[1], anchor[2], 14]),
                        };
                    }
                    Style::Dub => {
                        self.keys = pattern(&[anchor[0], anchor[0] + 3]);
                    }
                    Style::Deep => {
                        self.keys = pattern(&[3, 9, 12]);
                    }
                    Style::House => {
                        self.keys = self.house_feel().answer(finger, true);
                    }
                }
            }
            if part == 1 && turn == 6 {
                self.keys &= 0x03ff;
                if self.style == Style::Dub {
                    self.keys |= 1 << 13;
                }
            }
            if matches!(turn, 2 | 6) && bar >= 8 {
                let pair = if self.foot % 2 == 1 {
                    pattern(&[9, 14])
                } else {
                    pattern(&[10, 13])
                };
                self.bass = (self.bass & 0x00ff) | pair;
            }
            if turn == 7 && self.style == Style::Minimal {
                self.keys &= if part == 0 { 0x00ff } else { 0x003f };
            }
            if variety > 0.63 && part == 2 && turn.is_multiple_of(2) {
                self.bass = (self.bass & 0x0fff) | 1 << 15;
            }
        }
        // Each branch has a rhythmic consequence. A held chord leaves
        // space for the outgoing bass. A lift changes the pickup only.
        match action {
            Action::Space => {
                self.keys &= self.keys.wrapping_neg();
                if !blending && turn % 2 == 1 {
                    self.bass &= 0x0fff;
                }
                if blending && self.style == Style::Minimal {
                    self.keys |= 1 << anchor[1];
                }
            }
            Action::Lift if turn.is_multiple_of(2) => {
                if self.style == Style::Minimal {
                    self.bass |= 1 << 14;
                } else if self.style != Style::Dub {
                    self.keys |= 1 << (13 + (self.foot % 2));
                }
            }
            Action::Answer if answer => {
                self.keys &= 0x0fff;
                if self.style == Style::House && turn != 7 {
                    self.bass |= 1 << 13;
                }
            }
            Action::Return if turn.is_multiple_of(4) => {
                [self.bass, self.keys] = self.cell_masks;
            }
            _ => {}
        }
        // Some dub records ask the delay to play the second half of
        // the pattern. The bass line continues through these vacancies.
        if self.style == Style::Dub && !blending {
            match setup {
                0 if turn == 1 || turn == 7 || (turn == 5 && part != 2) => self.keys = 0,
                0 if turn != 3 && turn != 6 => self.keys &= self.keys.wrapping_neg(),
                1 if part == 0 && turn == 3 => self.keys = 0,
                2 if turn.is_multiple_of(2) => self.keys &= self.keys.wrapping_neg(),
                _ => {}
            }
        }
        if self.bass == 0 {
            self.bass = self.cell_masks[0].isolate_lowest_one();
        }
        if !blending {
            self.minimal_parts()
        }
        self.keys = self.subject.rhythm(self, self.keys);
        self.phrase_masks = [self.bass, self.keys];
        (self.keys, self.bass) = self.program.sequence(bar, part, self.keys, self.bass);
        self.bass_pickups = self.bass_phrase();
        self.bass |= self.bass_pickups;
        self.sequence_masks = [self.bass, self.keys];
        self.written = self.keys;
    }
    pub fn harmonic(&self) -> Chord {
        self.harmonic_pair((self.age % 8 / 2) as usize)
    }
    pub fn harmonic_pair(&self, k: usize) -> Chord {
        if self.development.extended() {
            return self.development.chord(self.map.at(self.age), k);
        }
        let degree = {
            let i = self.route as usize;
            match self.style {
                Style::Minimal => {
                    // Most of the first record is a pedal. Let one
                    // contrasting root colour the development and resolve.
                    match (self.material(self.age / 8 * 8 + 2 * k as u32), k) {
                        (1, 2) => 3,
                        (2, 1 | 2) if self.turn == 0 => 1,
                        (3, 0) => 3,
                        (3, 1) => 4,
                        _ => 5,
                    }
                }
                Style::Dub => [[5, 5, 3, 5], [5, 5, 5, 4], [5, 1, 5, 5], [5, 5, 3, 3]][i][k],
                Style::Deep => [[5, 3, 0, 4], [5, 1, 3, 4], [5, 3, 1, 4], [5, 0, 3, 1]][i][k],
                Style::House => [[5, 5, 1, 3], [5, 1, 5, 4], [5, 3, 5, 1], [5, 3, 0, 4]][i][k],
            }
        };
        // The first pair may open on a related chord and lead back to the
        // tonic. The approach, reprise and incoming bass retain their target.
        let degree = if k == 0 && self.age < 8 {
            let choice = self.program.motif as usize;
            match self.style {
                Style::Minimal => [5, 1, 5, 5, 3, 5, 1, 5][choice],
                Style::Dub => [5, 3, 1, 5, 5, 1, 5, 3][choice],
                Style::Deep => [1, 3, 0, 5, 5, 3, 1, 0][choice],
                Style::House => [5, 0, 3, 1, 0, 5, 3, 5][choice],
            }
        } else {
            degree
        };
        let degree = match (self.style, self.path[k / 2].action, k % 2) {
            (Style::Deep | Style::House, Action::Space, 1) if k < 3 => 5,
            (Style::Deep | Style::House, Action::Lift, 1) => [3, 1, 0, 4][self.route as usize],
            (Style::Dub, Action::Lift, 1) => 3,
            (Style::Minimal, Action::Answer, 1) if self.program.tone.is_multiple_of(3) => 3,
            _ => degree,
        };
        let destination = self.map.at(self.age / 8 * 8 + 2 * k as u32);
        let degree =
            if destination.at >= 8 && destination.role == Role::Recall && destination.offset < 2 {
                5
            } else {
                degree
            };
        self.chord(degree)
    }
    pub fn chord(&self, degree: usize) -> Chord {
        let mut c = Chord::new(self.key, degree, false);
        c.bass = in_register(c.bass, 29);
        c.guide = c.bass
            + match degree {
                0 | 3 => 4,
                4 => 5,
                _ => 3,
            };
        c.support = c.bass + 7;
        c.color = c.bass
            + match degree {
                0 | 3 => 11,
                4 => 9,
                _ => 10,
            };
        c.mask = c
            .anchors()
            .into_iter()
            .fold(bit(c.bass + 2), |m, n| m | bit(n));
        c
    }
    pub fn low_note(&self, s: u8, chord: Chord) -> (i32, f32, u8) {
        if let Some(played) = self.inflection(s, chord) {
            return played;
        }
        let root = chord.bass;
        let bar = self.age % 8;
        let start = (self.bass & ((1 << s) - 1)) == 0;
        let skip = s >= 13 && bar % 2 == 1;
        let passing = !start && s % 4 != 2;
        let (pickup, reason) = if !start
            && s >= 9
            && self.direction().action == Action::Answer
            && self.style != Style::Minimal
            && self.age % 2 == 1
        {
            (chord.guide - root, 8)
        } else if !start && s >= 13 && self.direction().action == Action::Lift {
            (chord.color - root, 9)
        } else if skip && self.foot.is_multiple_of(2) {
            (12, 1)
        } else if skip || passing && s > 6 && (self.turn == 1 || bar >= 4) {
            (7, if skip { 2 } else { 3 })
        } else if s == 10 && self.foot == 2 && bar % 4 == 2 {
            (12, 4)
        } else {
            (0, if start { 5 } else { 6 })
        };
        let weight = if start {
            1.
        } else if passing || skip {
            0.69
        } else {
            0.88
        };
        (root + pickup, weight, reason)
    }
}

/// Search all six orders against a frozen previous voicing. Keep a guide
/// tone in each chord, prefer common tones and avoid a low minor second.
pub fn voice(c: Chord, previous: [i32; 3], ninth: bool) -> ([i32; 3], crate::trace::Voicing) {
    let keys = [c.guide, c.color, if ninth { c.bass + 2 } else { c.support }];
    let mut decision = crate::trace::Voicing::from_previous(previous);
    decision.ninth = ninth as u8 as f32;
    let mut result = [0; 3];
    for i in 0..3 {
        for j in 0..3 {
            if i == j {
                continue;
            }
            for lo in 48..=60 {
                if (lo - keys[i]).rem_euclid(12) != 0 {
                    continue;
                }
                let mid = in_register(keys[j], lo + 3);
                let hi = in_register(keys[3 - i - j], mid + 2);
                if hi > 75 || hi - lo > 20 {
                    continue;
                }
                let notes = [lo, mid, hi];
                let cost = notes
                    .iter()
                    .zip(previous)
                    .map(|(n, old)| {
                        let d = (n - old).abs();
                        d * 3 + 3 * (d - 5).max(0)
                    })
                    .sum::<i32>()
                    + (hi - 67).abs() * 2
                    + (hi - lo - 12).abs()
                    + (mid - lo - 6).abs();
                if decision.offer(notes, cost) {
                    result = notes;
                }
            }
        }
    }
    debug_assert!(decision.count > 0.);
    (result, decision)
}

impl Chord {
    /// Voice a fixed melody with one or two free fingers. A low theme can
    /// sound inside the chord. The top of the grip need not be the theme.
    pub(crate) fn around(
        self,
        melody: i32,
        previous: [i32; 3],
        mut space: crate::harmony::Spacing,
        bass: i32,
        count: usize,
    ) -> crate::trace::Voicing {
        use crate::harmony::distance;
        debug_assert!((1..=3).contains(&count));
        let mut best = crate::trace::Voicing::from_previous(previous);
        best.top = melody as f32;
        if bass > 0 {
            space.bass(bass);
        }
        let floor = 47.max(bass + 7).max(melody - 16);
        let ceiling = 73.min(melody + 16);
        let free = |&p: &i32| {
            self.contains(p)
                && space.clear(p)
                && distance(p, melody) >= 2
                && p.abs_diff(melody) >= 3
        };
        // Compare shapes of equal size. Only drop a finger when the
        // neighbouring parts or the register rule out the wider grip.
        for size in (2..=count).rev() {
            for p in (floor..=ceiling).filter(free) {
                let start = if size == 2 { 0 } else { p + 3 };
                let end = if size == 2 { 0 } else { ceiling };
                for q in start..=end {
                    if q > 0 && (!free(&q) || distance(p, q) < 2) {
                        continue;
                    }
                    let mut notes = [p, q, melody];
                    notes.sort_unstable();
                    let [lo, mid, high] = notes;
                    if high - mid > 11 || (lo != 0 && (mid - lo > 11 || high - lo > 16)) {
                        continue;
                    }
                    let added = bit(p) | if q > 0 { bit(q) } else { 0 };
                    let tones = bit(melody) | added;
                    let mut cost = 24 * i32::from(tones & bit(self.guide) == 0)
                        + 16 * i32::from(tones & bit(self.color) == 0)
                        + 8 * i32::from(bass > 0 && added & bit(bass) != 0)
                        + (high - mid - 5).abs()
                        + (high - 66).abs();
                    if lo != 0 {
                        cost += (mid - lo - 6).abs() + (high - lo - 11).abs();
                    }
                    // Keep common notes even if a hand has changed size.
                    for n in [p, q].into_iter().filter(|&n| n != 0) {
                        if let Some(d) = previous
                            .iter()
                            .filter(|&&old| old > 0)
                            .map(|&old| (n - old).abs())
                            .min()
                        {
                            cost += 2 * d + (d - 5).max(0) - 5 * i32::from(d == 0);
                        }
                    }
                    if best.offer(notes, cost) {
                        best.ninth = f32::from(tones & bit(self.bass + 2) != 0);
                    }
                }
            }
            if best.count > 0. {
                return best;
            }
        }
        best.offer([0, 0, melody], 0);
        best
    }
}
