//! A repeated pair carries the half-time piece. Only its owner may add
//! attacks. The longer line stretches an existing accent, taking its place.
//! No random draws here: silence and articulation are part of the phrase.
use super::{Action, Development, Moment, Role};

/// How long the hand rests on an accent and where it picks up the
/// next one. These are different phrasings of the same two-bar metre.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Hand {
    Eighths = 1,
    ThreeThreeTwo,
    Held,
    Offbeat,
}

impl Hand {
    fn for_pattern(pattern: u8) -> Self {
        match pattern {
            1 | 4 => Self::Eighths,
            2 | 5 => Self::ThreeThreeTwo,
            0 | 6 => Self::Held,
            3 | 7 => Self::Offbeat,
            _ => unreachable!(),
        }
    }

    fn attacks(self, pos: u8, growth: u8, rotation: u8) -> u16 {
        let alternate = rotation % 2 == 1;
        let odd = pos % 2 == 1;
        let mut mask = match self {
            Self::Eighths => {
                if odd {
                    0x5545
                } else {
                    0x5555
                }
            }
            Self::ThreeThreeTwo => {
                if odd {
                    if alternate { 0x1044 } else { 0x1104 }
                } else {
                    0x1041
                }
            }
            Self::Held => {
                if odd {
                    if alternate { 0x0101 } else { 0x0040 }
                } else if alternate {
                    0x0404
                } else {
                    0x0101
                }
            }
            Self::Offbeat => {
                if odd {
                    0x0414
                } else {
                    0x4424
                }
            }
        };
        if pos % 4 == 2 {
            mask = match self {
                Self::Held => mask | 0x1000,
                Self::Offbeat => 0x1084,
                Self::ThreeThreeTwo => mask | 0x0010,
                Self::Eighths => mask,
            };
        }
        if growth == 1 && odd && pos != 3 {
            mask &= 0x1505;
        }
        if growth == 2 && pos != 3 {
            mask |= match self {
                Self::Eighths if odd => 0x1010,
                Self::Eighths => 0,
                Self::Held => 0x0410,
                Self::ThreeThreeTwo => {
                    if odd {
                        0x0040
                    } else {
                        0x0404
                    }
                }
                Self::Offbeat => 0x0100,
            };
        }
        if pos == 7 {
            mask &= 0x0555;
        }
        mask
    }
}
#[derive(Clone, Copy)]
pub struct Rhythm {
    pub kick: u16,
    pub bass: u16,
    pub backbeat: u16,
    pub hats: u16,
    pub open: u16,
}

#[derive(Clone, Copy)]
pub struct PedalBar {
    pub parts: [u16; 2],
    hand: Hand,
    pub ties: u16,
    pub rhythm: Rhythm,
    pub string: Option<i32>,
    pub cadence: bool,
    pub turn: bool,
    gesture: u8,
    pub exposed: bool,
    receding: f32,
    shade: bool,
    focus: f32,
    pub colour: f32,
    pub distance: f32,
    high: i32,
    project_high: bool,
    low: i32,
    cell: u8,
    stress: u8,
    pos: u8,
}

impl Development {
    /// A solo pickup belongs to the same drum sentence as the body.
    /// Both the stage and the score read this many bars of bass alone.
    pub fn drum_entry(self) -> u8 {
        match self.pattern {
            2 | 4 => 2,
            6 => 4,
            _ => 0,
        }
    }

    pub fn bass_alone(self, m: Moment) -> bool {
        m.role == Role::Theme && m.offset < self.drum_entry()
    }

    pub fn pedal_rhythm(self, m: Moment) -> Rhythm {
        use Role::*;
        let odd = !m.offset.is_multiple_of(2);
        let pos = m.offset % 8;
        let turn = usize::from(self.pattern % 4);
        let cut = matches!(m.role, Suspend | Space);
        let last = m.left == 1;
        let release = m.role == Close && m.left <= 4;
        let half = matches!(m.role, Theme | Response);
        let first = m.role == Theme;
        let unaccompanied = self.bass_alone(m);
        let brush = first && matches!(self.pattern, 5 | 7);
        let hats_in = !half && m.role != Space && !release;
        // One drummer, two bars. Leave the first beat of the second
        // bar to the bass. The quiet pickup points into the next pair.
        let mut kick = if cut {
            0
        } else if odd {
            if last || release {
                0
            } else if pos == 5 && self.pattern > 3 {
                0x1000
            } else {
                0x4000
            }
        } else {
            [0x1041, 0x1011, 0x1011, 0x1009][turn]
        };
        let mut bass = if cut {
            // Removing the kick exposes a long, quiet tonic. Its
            // release covers the crossing into the next bar.
            u16::from(!odd)
        } else if odd {
            [0x1451, 0x1451, 0x0445, 0x1441][turn]
        } else {
            [0x0514, 0x0544, 0x0544, 0x0442][turn]
        };
        if unaccompanied {
            kick = 0;
            bass = if odd {
                0x0401
            } else if self.pattern == 6 {
                0x0441
            } else {
                0x1051
            };
        } else if first && self.pattern == 0 && m.offset == 0 {
            // Leave one full bar to the drum. Bring in the bass
            // before the first backbeat so it never sounds alone.
            bass = 0;
        }
        if !cut && !unaccompanied && pos % 4 == 3 && !last && m.role != Mix {
            // The fourth bar ends with a bass pickup, in place of
            // hammering the last offbeat of every pair with the drum.
            kick = 0;
            bass |= 0x4000;
        }
        if m.role == Crest && m.offset < 8 && odd {
            kick = 0;
        }
        if m.role == Mix {
            // In a handover both players can see the downbeat. Only
            // the deck that has taken the bass is allowed to sound it.
            kick |= 1;
        }
        bass &= !kick;
        let backbeat = if m.role == Space || unaccompanied || half && !odd {
            0
        } else {
            0x100
        };
        let hats = if brush {
            if odd { 0x4040 } else { 0x4444 }
        } else if !hats_in {
            0
        } else if m.role == Suspend {
            0x4444
        } else if m.role == Rise && m.offset < 16 {
            [0x4444, 0x5555, 0x4545, 0x5454][turn]
        } else {
            0x5555
        } & !backbeat;
        let open = if pos == 7 && !last && !cut && m.offset >= 8 {
            hats & 0x4000
        } else {
            0
        };

        Rhythm {
            kick,
            bass,
            backbeat,
            hats,
            open,
        }
    }

    pub fn pedal(self, m: Moment, action: Action) -> PedalBar {
        use Role::*;
        let odd = !m.offset.is_multiple_of(2);
        let pos = m.offset % 8;
        let run = m.offset / 8;
        let turn = usize::from(self.pattern % 4);
        let progress = f32::from(m.offset) / f32::from(m.offset + m.left);
        let cut = matches!(m.role, Suspend | Space);
        let last = m.left == 1;
        let at_home = matches!(m.role, Response | Recall) && m.offset < 2;
        let release = m.role == Close && m.left <= 4;
        // A long crescendo opens the same instrument. The first withdrawal
        // exposes its decay, the second strips it back to the initial pair.
        let (colour, distance, focus) = match m.role {
            Theme => (0.08, 0., 0.),
            Response => (0.065 + 0.16 * progress, 1., 0.68),
            Rise => (0.26 + 0.66 * progress, 1., 0.67 + 0.3 * progress),
            Suspend => (0.48 - 0.29 * progress, 1.02 - 0.27 * progress, 0.32),
            Crest => (0.29 + 0.58 * progress, 0.98, 0.81),
            Space => (0.06 + 0.08 * progress, 0.75 + 0.21 * progress, 0.27),
            Recall => (0.36 + 0.62 * progress, 1., 0.91),
            Close => (0.84 - 0.53 * progress, 0.98 - 0.32 * progress, 0.55),
            _ => (0.17, 0.54, 0.45),
        };
        // The pivot stays in one register across the entire piece. Answer
        // it a fourth or a fifth below, occasionally turning through the
        // third. A note is never "corrected" into another octave.
        let pole = [17, 19, 19, 22][turn];
        let side = [15, 17, 15, 19][turn];
        let mut low = match self.route[usize::from(pos / 2)] {
            0 => pole,
            1 => side,
            2 => 15,
            _ => 22,
        };
        if matches!(self.pattern, 1 | 5) && pos >= 4 {
            low = side;
        }
        if m.role == Suspend {
            low = low.max(17);
        }
        if m.role == Space && last {
            // Anticipate the returned harmony before the register drops.
            low = pole;
        }
        // The octave projection stays in the comfortable middle of
        // the instrument. Choose the repeated tone for the full pair
        // before either hand is assigned, including the last pickup.
        let tonic = super::in_register(self.centre, 26);
        if tonic + low + 12 > 69 {
            low = 19;
        }
        let mut cell = (self.pattern + self.rotation * 2) % 4;
        // Reserve the octave of the repeated tone for the whole pair.
        // Otherwise a high minor third and the projected lower third
        // become the same physical key, sometimes in the next bar.
        let high = if self.pattern >= 4 && self.octave == 2 && low > 15 {
            27
        } else {
            24
        };
        let cadence = m.role == Crest && last;
        let hand = Hand::for_pattern(self.pattern);
        let turn_in_phrase = pos == 3
            && !matches!(m.role, Theme | Space | Mix)
            && !release
            && (hand == Hand::Eighths || run.is_multiple_of(2));
        // The phrase is first stated, then shortened, then expanded
        // from the same accent. Its seed chooses the location of the
        // stress; the two hands still share every substitution.
        let gesture = if at_home {
            0
        } else {
            match (m.role, run) {
                (Rise, 2..=5) | (Crest, 0..=1) => 1,
                (Rise, 6..) | (Crest, _) | (Recall, 2..) | (Close, _) => 2,
                _ => 0,
            }
        };
        let mut grid = if matches!(m.role, Theme | Mix) {
            0
        } else {
            hand.attacks(pos, gesture, self.rotation)
        };
        if grid != 0 {
            if !at_home && pos >= 4 && run % 2 == 1 {
                match action {
                    Action::Space => {
                        // Hold the attack rather than inventing a filler.
                        if grid.count_ones() > 1 {
                            grid &= !(1 << grid.ilog2());
                        }
                    }
                    Action::Answer => cell ^= 2,
                    Action::Lift if pos == 6 => grid |= 0x4000,
                    _ => {}
                }
            }
            if (m.role == Suspend && m.offset >= 8 || release) && grid.count_ones() > 1 {
                grid &= if odd { 0x0505 } else { 0x1155 };
            }
            if last && (cut || release) {
                grid &= 0x0055;
            }
            if turn_in_phrase {
                // One passing minor sixth points at the fourth. Release
                // the fifth in advance; leave room after the pickup.
                grid = (grid & 0x0155)
                    | if self.pattern & 2 == 0 {
                        0x5400
                    } else {
                        0x1400
                    };
            }
            if cadence {
                grid = 0x0115;
            }
            if m.role == Space {
                // The previous note already owns the first downbeat.
                // Resume in the upper register with a rounded pair.
                grid = match m.offset {
                    0 => 0,
                    1 | 3 => 0x4511,
                    2 | 4 => 0x1141,
                    _ if last => 0x1055,
                    _ => 0x5151,
                };
            }
        }
        // A breath takes one of the pair's accents and extends it. In
        // between statements there is no obligate answering instrument.
        let sing = match m.role {
            Crest => m.offset >= 16 && m.left > 8,
            Recall => m.offset >= 12 && m.left > 4,
            Close => !release,
            _ => false,
        };
        let answer = if m.role == Space && last {
            1 << 12
        } else if sing {
            match pos {
                0 if run.is_multiple_of(2) => 1 << 2,
                0 => 1,
                1 if run % 2 == 1 => 1 << 6,
                2 if run.is_multiple_of(2) => 1,
                4 => 1 << 2,
                5 if m.role == Recall && run >= 3 => 1 << 10,
                _ => 0,
            }
        } else {
            0
        } & grid;
        // Thin the accompaniment before a long entry, leaving the
        // beat immediately after its attack unoccupied as well.
        if answer != 0 {
            grid &= !(answer | answer << 1 | answer << 2);
        }
        // Extend the repeated tone across the barline, without an
        // intervening re-attack or a competing solo on its release.
        let sustain = !odd
            && m.left > 2
            && match m.role {
                Rise => m.offset >= 16 && pos != 2,
                Crest => pos != 2 && m.offset >= 4 && (m.offset < 14 || m.left <= 8),
                Recall => pos != 2 && (4..10).contains(&m.offset),
                _ => false,
            };
        let mut bar = PedalBar {
            parts: [grid, answer],
            hand,
            ties: 0,
            rhythm: self.pedal_rhythm(m),
            string: sustain.then_some(low + 12),
            cadence,
            turn: turn_in_phrase,
            gesture,
            exposed: m.role == Space,
            receding: match m.role {
                Response => 0.55,
                Rise => 0.55 - 0.44 * progress,
                Crest => 0.56 - 0.42 * progress,
                Recall => 0.39 - 0.25 * progress,
                Suspend | Space => 0.2,
                _ => 0.34,
            },
            shade: cut,
            focus,
            high,
            project_high: tonic + high + 12 <= 69,
            low,
            cell,
            pos,
            stress: self.voicing,
            colour,
            distance,
        };
        if hand == Hand::Eighths && !matches!(m.role, Theme | Mix | Space) && !cadence {
            bar.join_repeats(at_home, run, action);
        }
        bar
    }
}

impl PedalBar {
    pub fn phrasing(self) -> u8 {
        self.hand as u8
    }
    /// Both sides of a phrase share one gesture in milliseconds.
    /// Let the hand breathe behind the beat and catch up before the
    /// following downbeat. Neither the tempo nor the foot drifts.
    pub fn placement(self, step: u8) -> f32 {
        let pulse = if self.pos.is_multiple_of(2) {
            [3.4, 7.5, 5.1, 2.8, 6.2, 7.4, 4.7, -0.6]
        } else {
            [4.6, 3.0, 1.8, 6.9, 4.1, 1.4, 2.4, -1.4]
        };
        let curve = pulse[usize::from(step / 2)];
        match self.hand {
            Hand::Eighths => curve,
            Hand::Held => 2.1 + curve * 0.82,
            Hand::ThreeThreeTwo => curve * 0.61 + if step == 6 { 2. } else { -1.7 },
            Hand::Offbeat => curve * 0.55 + if step % 2 == 1 { -3.2 } else { 2.3 },
        }
    }

    /// Phrase before synthesis. An unaccented repetition of a held
    /// pitch can be a tied eighth instead of another picked onset.
    fn join_repeats(&mut self, head: bool, run: u8, action: Action) {
        let span = if head { 0 } else { run % 4 };
        let mut strokes = self.parts[0];
        let strong = if self.turn { 0x5501 } else { 0x0101 };
        // On an answering bar of a repeated pitch, let the hand
        // stay down. Preserve the backbeat and the two-note turn.
        let release =
            !head && (action == Action::Space || self.shade) || self.pos % 2 == 1 && !self.turn;
        let preference = if release {
            0x5555
        } else {
            [0x4044, 0x1014, 0x4410, 0x1044][usize::from((self.stress + self.pos + span) % 4)]
        };
        while strokes != 0 {
            let at = strokes.trailing_zeros() as u8;
            strokes &= strokes - 1;
            if at >= 14 {
                break;
            }
            let next = 1 << (at + 2);
            if next & strokes & preference & !strong != 0
                && self.interval(at) == self.interval(at + 2)
            {
                strokes &= !next;
                self.parts[0] &= !next;
                self.ties |= 1 << at;
            }
        }
    }

    /// Choose an interval in the current cell before projecting the
    /// accent into the free octave. A passing tone never takes its place.
    pub fn interval(self, step: u8) -> i32 {
        let i = step / 2;
        let extended = self.parts[1] & (1 << step) != 0;
        // A displaced answer prolongs the anchor. Only the opening
        // downbeat may extend the upper note of the pair.
        if extended && (step != 0 || !self.project_high) {
            return self.low;
        }
        if self.exposed && !extended {
            return if (self.pos + i).is_multiple_of(3) {
                self.high + 12
            } else {
                self.low + 12
            };
        }
        if self.turn && step >= 10 {
            return if step == 12 && self.gesture > 0 {
                24
            } else {
                20
            };
        }
        if self.cadence && step == 8 {
            return 19;
        }
        if self.hand != Hand::Eighths {
            let pair = self.pos % 4;
            return match self.hand {
                Hand::Held => match (pair, step) {
                    (0, 0..=2) | (2, 8..=12) => self.high,
                    (1, _) | (3, _) => self.low,
                    _ => 19,
                },
                Hand::ThreeThreeTwo => match step {
                    0 if pair == 0 => self.high,
                    6 if pair == 2 => self.high,
                    12 if pair == 0 => {
                        if self.pos < 4 && !self.shade {
                            15
                        } else {
                            17
                        }
                    }
                    _ => self.low,
                },
                Hand::Offbeat => {
                    if pair == 0 && step == 5 || pair == 1 && step == 4 {
                        self.high
                    } else if pair == 2 && step >= 7 {
                        17
                    } else {
                        self.low
                    }
                }
                Hand::Eighths => unreachable!(),
            };
        }
        let head = [0b0010_0010, 0b0010_0101, 0b0100_0100, 0b0001_0101][self.cell as usize];
        let upper = if self.shade && self.pos.is_multiple_of(4) {
            0b0001_0000
        } else if self.pos.is_multiple_of(4) {
            if self.gesture == 2 {
                head | 0b0100_0000
            } else {
                head
            }
        } else if self.pos % 4 == 3 {
            0b0010_0100
        } else if self.gesture == 2 && self.pos % 2 == 1 {
            [0b0100_1000, 0b0101_0001, 0b0010_0010, 0b0100_0100][self.cell as usize]
        } else {
            0b0000_0001 << ((self.pos + self.stress) % 6)
        };
        // The second beat of a quiet response is often a rest.
        // If the sole upper accent fell there, bend the next written
        // stroke towards the repeated pitch from a neighbouring degree.
        if self.pos % 4 == 1 && upper == 1 << 2 && self.parts[0] & (1 << 4) == 0 && step == 6 {
            // The fourth and fifth both clear an octave-high bass.
            return if matches!(self.low, 15 | 19) { 17 } else { 19 };
        }
        if self.gesture == 2 && self.pos == 6 && i == 5 {
            return 15;
        }
        if upper & (1 << i) != 0 {
            self.high
        } else {
            self.low
        }
    }
    pub fn hold(self, step: u8) -> u8 {
        if self.exposed || self.ties & (1 << step) != 0 {
            return 8;
        }
        match self.hand {
            Hand::Held => 20,
            Hand::ThreeThreeTwo => {
                if step == 12 {
                    6
                } else {
                    10
                }
            }
            Hand::Offbeat => {
                if self.pos.is_multiple_of(2) {
                    6
                } else {
                    8
                }
            }
            Hand::Eighths => 4,
        }
    }

    pub fn touch(self, step: u8) -> (f32, f32) {
        let i = usize::from(step / 2);
        // Two linked gestures: a forward stroke and a quieter one
        // leaning into the second backbeat. Accents change colour
        // more than gain. The intervening strokes stay audible.
        let gesture = if self.pos.is_multiple_of(2) {
            [0.98, 1., 0.72, 0.71, 0.38, 0.43, 0.20, 0.34][i]
        } else {
            [0.24, 0.21, 0.13, 0.66, 0.27, 0.60, 0.32, 0.23][i]
        };
        let gesture = match self.hand {
            Hand::Held => 0.37 + 0.52 * gesture,
            Hand::Offbeat => {
                if step == 5 || step == 7 {
                    1.
                } else {
                    gesture * 0.66
                }
            }
            Hand::ThreeThreeTwo => {
                if step == 6 {
                    0.92
                } else {
                    gesture * 0.83
                }
            }
            Hand::Eighths => gesture,
        };
        let bar = [1., 0.93, 0.39, 0.48, 0.91, 0.78, 0.47, 0.28][usize::from(self.pos)];
        let push = if !self.pos.is_multiple_of(2) && i == 3 + usize::from(self.stress % 3) {
            0.23
        } else {
            0.
        };
        let accent = if self.turn && step >= 10 {
            if step == 10 { 0.44 } else { 0.24 }
        } else {
            (gesture * bar + push) * self.focus
        };
        let force = if self.gesture == 1 && self.pos % 4 >= 2 && !self.turn {
            0.52 + 0.43 * accent
        } else {
            0.57 + 0.43 * accent
        };
        // A phrase retreats after its two front strokes. The small
        // pickup at the end of bar four is part of the next breath.
        let away = if self.turn && step >= 10 {
            0.27
        } else {
            ((f32::from(self.pos % 4) + f32::from(step) / 16.) * 0.85).min(1.)
        };
        let distance = self.receding * away;
        let colour = self.colour * (0.69 + 0.62 * accent) + 0.17 * accent;
        (
            force * (1. - 0.52 * distance),
            (colour * (1. - distance)).min(1.),
        )
    }
}
