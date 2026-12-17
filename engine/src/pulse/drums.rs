//! One drummer plays a two-bar cell. Bass and drums keep their own
//! pulse through a rest in the upper voices. A variation moves a pickup
//! or opens the cymbal, never all the accents at once.
use super::{Method, Style, Track, house::Feel, sequence::Sequence};
use crate::movement::Role;

const FOUR: u16 = 0x1111;
const AND: u16 = 0x4444;
const BACK: u16 = 0x1010;

struct Pattern {
    hat: u16,
    open: u16,
    clap: u16,
    skin: u16,
    shake: u16,
}

impl Track {
    fn drums(&self) -> Pattern {
        let pair = |a, b| if self.age.is_multiple_of(2) { a } else { b };
        let cell = self.program.rhythm as usize % 4;
        let lift = matches!(self.moment.role, Role::Rise | Role::Crest);
        let breath = self.age % 4 == 3;
        let answers = [0x0802, 0x2020, 0x8208, 0x0880][cell];
        let hand = pair(answers, [0x0280, 0x0808, 0x2080, 0x0202][cell]);
        let hat_tail = pair(0x0040, 0x4000);
        match self.style {
            Style::Minimal => match self.subject.method {
                // A pitched pulse, with an answering rim on the short side of the bar.
                Method::Arch => Pattern {
                    hat: AND | pair(0x0802, 0x8020),
                    open: if lift { 0x4040 } else { hat_tail },
                    clap: if self.drum == 3 || lift { BACK } else { 0x1000 },
                    skin: hand,
                    shake: if lift { 0x2222 } else { pair(0x2080, 0x0802) },
                },
                // The three-step keyboard walks against an unbroken offbeat.
                Method::Riff => Pattern {
                    hat: AND | if lift { 0x2222 } else { 0 },
                    open: if lift { 0x0404 } else { 0x0400 },
                    clap: pair(0x0010, 0x1000),
                    skin: if breath { hand } else { 0 },
                    shake: [0x8888, 0x2202, 0x8088, 0x0222][cell],
                },
                // A two-pitch hand pattern. Leave the fourth beat of
                // the second bar available for a short response.
                Method::Pedal => Pattern {
                    hat: pair(0x4404, 0x4440),
                    open: if lift { hat_tail } else { 0 },
                    clap: if breath { 0x0010 } else { 0x1000 },
                    skin: hand | pair(0x2088, 0x0822),
                    shake: if lift { 0xaaaa } else { 0x2222 },
                },
                Method::Period => Pattern {
                    hat: AND | pair(0x0088, 0x2200),
                    open: if lift { 0x4444 } else { pair(0x0404, 0x4040) },
                    clap: BACK,
                    skin: pair(0x0800, 0x0020) | if lift { hand } else { 0 },
                    shake: pair(0x2200, 0x0088),
                },
            },
            // Fewer midrange strikes leave the repeat audible.
            Style::Dub => Pattern {
                hat: if self.drum == 2 && !lift {
                    pair(0x4404, 0x4044)
                } else {
                    AND
                },
                open: if lift { 0x4040 } else { hat_tail },
                clap: if cell == 0 || lift {
                    BACK
                } else {
                    pair(0x1000, 0x0010)
                },
                skin: hand & pair(0x00ef, 0xef00),
                shake: if self.drum == 0 {
                    0x1111
                } else {
                    pair(0x0820, 0x2080)
                },
            },
            Style::Deep => Pattern {
                hat: AND | if breath { 0x0008 } else { pair(0x0820, 0x8002) },
                open: if lift { AND } else { 0x4040 },
                clap: if self.drum == 0 && breath {
                    0x0010
                } else {
                    BACK
                },
                skin: hand | if lift { 0x0208 } else { 0 },
                shake: [0x8888, 0x2222, 0x8282, 0x2828][cell],
            },
            Style::House => match self.house_feel() {
                Feel::Octaves => Pattern {
                    hat: AND,
                    open: 0x4040,
                    clap: BACK,
                    skin: hand,
                    shake: pair(0x2222, 0x8888),
                },
                Feel::Skip => Pattern {
                    hat: pair(0x4486, 0x6844),
                    open: 0x0404,
                    clap: BACK,
                    skin: hand,
                    shake: 0x0880,
                },
                // Let the long chord carry the first beat. The player
                // answers the two bass placements with a different foot
                // pattern, including when both records use the same kit.
                Feel::Hold => Pattern {
                    hat: AND | pair(0x0800, 0x0080),
                    open: [pair(0x0404, 0x0440), hat_tail, 0x0404, 0x4040][cell],
                    clap: BACK,
                    skin: 0,
                    shake: [0x2222, 0x2020, 0x8088, 0x0202][cell],
                },
                Feel::Tresillo => Pattern {
                    hat: pair(0x4440, 0x4404),
                    open: hat_tail,
                    clap: BACK,
                    skin: if self.program.rhythm.is_multiple_of(2) {
                        0x1041
                    } else {
                        0x4104
                    },
                    shake: pair(0x2020, 0x0808),
                },
            },
        }
    }
}

impl Sequence {
    pub(super) fn percussion(&mut self, tr: Track, mixing: bool) {
        let d = tr.drums();
        self.relax = !mixing && tr.reduced();
        self.kick = FOUR;
        self.clap = d.clap;
        self.hats = d.hat;
        self.wanted = d.open;
        self.skins_raw = d.skin;
        self.shaker = d.shake;
        let end = tr.age % 8 == 7;
        if !mixing {
            if let Some(turn) = tr.deep_turn() {
                turn.drums(self);
                self.skins_raw = 0;
            } else if let Some(variation) = tr.breakdown() {
                variation.write(tr, self);
                self.skins_raw = 0;
            } else if self.relax {
                // The break is a phrase. Keep the offbeat in the gaps,
                // with only one kick lifted on the approach to its end.
                self.hats &= AND;
                self.clap &= 0x1000;
                self.wanted = 0;
                if tr.moment.offset == 1 {
                    self.kick = 0x0111;
                }
            } else if tr.age % 4 == 3 {
                // Place a pickup only at the drummer's own cadence.
                match tr.style {
                    Style::Minimal if tr.drum == 1 && !end => self.kick |= 0x4000,
                    Style::Dub if end && tr.drum == 0 => self.kick = 0x0111,
                    Style::House if tr.house_feel() == Feel::Skip => self.kick = 0x0511,
                    _ => {}
                }
            }
            if tr.age < 2 {
                self.shaker = 0;
                self.skins_raw &= 0x0f00;
                if !matches!(tr.style, Style::House) {
                    self.hats &= AND;
                    self.wanted &= 0x4000;
                    if tr.age == 0 && tr.drum.is_multiple_of(2) {
                        self.clap = 0;
                    }
                }
            }
        }
        if end {
            self.hats &= 0x0fff;
        }
    }

    // Resolve reservations once, after the intro and the actual first
    // kick are known. A shifted entrance must not steal a finger stroke.
    pub(super) fn fit_drums(&mut self, track: Track, energy: f32) {
        let age = track.age;
        let space = self.relax || age % 8 == 7 || energy <= 0.28;
        if space {
            self.skins_raw = 0;
            self.shaker = 0;
        }
        // The same player cannot play both hand drums and shaker.
        // A stick can replace a grace hat but never a keyboard onset.
        let voices = self.harmony | self.figure;
        let shift = u32::from(self.motif.delay(&track));
        let beat = self.motif.hand_rhythm(&track);
        // In rests put the *rhythm* of the keys in the drummer's hands.
        // Under a playing part, answer after the same interval instead.
        let contour = if voices == 0 || track.mechanical() {
            beat
        } else {
            beat.rotate_left(shift)
        };
        if age >= 2 && !space && (self.shaker | self.skins_raw) != 0 {
            if track.mechanical() {
                self.skins_raw |= contour;
            } else if age % 4 == 3 && voices == 0 && self.skins_raw != 0 {
                // Close the sentence with the hand, on the last weak
                // accent of the motif. No shaker doubles this pickup.
                if let Some(at) = (contour & !FOUR).checked_ilog2() {
                    self.skins_raw |= 1 << at;
                }
            } else {
                self.shaker |= contour & !FOUR;
            }
        }
        self.shake_raw = self.shaker;
        let skin = self.skins_raw & !(voices | self.clap | self.kick);
        let brush = self.shaker & !(voices | skin | self.hats | self.clap | self.kick);
        let mut free = skin | brush;
        let lift = matches!(track.moment.role, Role::Crest | Role::Rise);
        // One continuous part: preserve an identifying accent, vary one
        // pickup on the answer, and close the phrase with a shorter tail.
        let count = if track.mechanical() {
            [2, 2, 3, 2]
        } else if track.style == Style::Dub {
            [1, 2, 2, 1]
        } else if lift {
            [2, 3, 3, 2]
        } else {
            [2, 2, 3, 1]
        };
        let mut played = 0;
        for _ in 0..count[(age % 4) as usize] {
            if free == 0 {
                break;
            }
            let clean = free & !(self.bass | voices << 1 | voices >> 1);
            let pool = [free & contour, clean & skin, clean, free]
                .into_iter()
                .find(|p| *p != 0)
                .unwrap();
            let late = (age % 4 == 3 || age % 8 >= 4) ^ (played != 0);
            let at = if late {
                1 << pool.ilog2()
            } else {
                pool.isolate_lowest_one()
            };
            played |= at;
            free &= !(at | (at << 1) | (at >> 1));
        }
        self.skins = played & skin;
        self.hats &= !(self.skins & !AND);
        self.shaker = played & brush;
        self.echo_accents = played & contour;
        if self.wanted != 0
            && !track.development.extended()
            && !space
            && age >= 2
            && track.breakdown().is_none()
        {
            // Shape one lift around the band's answer, on the way to
            // the next bass attack. Release the pedal only if the hand
            // isn't about to play a note or a second metal stroke.
            let ready = self.hats & AND & !(voices | self.bass | self.skins);
            let room = ready & !((voices | self.shaker | self.hats | self.skins) >> 1);
            let before = room & (self.bass >> 1 | self.bass >> 3);
            let lift = if before != 0 {
                before
            } else {
                room & self.wanted
            };
            self.wanted = if age % 2 == 1 {
                lift.isolate_lowest_one()
            } else {
                lift.checked_ilog2().map_or(0, |at| 1 << at)
            };
        }
        self.open = self.wanted & self.hats & !self.accents();
    }
}
