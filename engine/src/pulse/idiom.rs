//! The bass articulation and chord rhythm belong to the record.
use super::{Method, Style, Track};

impl Track {
    pub(super) fn voicing_rhythm(&mut self) {
        let bar = self.age % 8;
        let odd = bar % 2 == 1;
        let group = (self.program.rhythm / 4) as usize;
        let finger = (self.program.rhythm % 4) as usize;
        match self.style {
            Style::Minimal => {
                // The high ostinato already supplies the offbeats. Leave
                // just two footprints below its longer bends.
                if self.registration() == 0 && finger == 1 {
                    self.bass = [0x0404, 0x0204, 0x4008, 0x2080][group];
                    self.keys = [0x2492, 0x4924, 0x1249, 0x4892][(self.program.motif % 4) as usize];
                }
            }
            Style::Dub => {
                // Let the same low note cross the return of its own echo.
                // The next chord can fall on either side of the backbeat.
                self.bass = [0x0204, 0x0802, 0x0408, 0x2040][group];
                if odd && bar != 7 {
                    self.bass |= 1 << [13, 14, 6, 2][finger];
                }
            }
            Style::Deep => {
                // An acoustic two-feel, the next root approached from a
                // neighbour. Keep barline pickups out of the next downbeat.
                self.bass = [0x0104, 0x0420, 0x0202, 0x0804][group];
                if bar & 2 != 0 {
                    self.bass |= [0x2000, 0x4000, 0x0040, 0x0080][finger];
                }
                if self.registration() == 1 {
                    self.keys = [0x0081, 0x0401, 0x0408, 0x0102][finger]
                }
            }
            Style::House => {}
        }
    }

    // The answer may move, but the bass has to carry the record even if
    // we mute both keyboards. Two recurrent footsteps belong to the same
    // player for the whole phrase. Never double an existing neighbour.
    pub(super) fn bass_phrase(&self) -> u16 {
        let place = self.age % 8;
        if self.age < 2 || self.reduced() || place == 7 {
            return 0;
        }
        let group = (self.program.rhythm / 4) as usize;
        let odd = self.age % 2 == 1;
        let pickup = match self.style {
            Style::Minimal => match self.subject.method {
                Method::Arch => [0x0244, 0x2404, 0x0488, 0x2424][group],
                Method::Riff => [0x4444, 0x4884, 0x2442, 0x2444][group],
                Method::Pedal => {
                    if odd {
                        0x0808
                    } else {
                        0x0440
                    }
                }
                Method::Period => {
                    if odd {
                        0x2404
                    } else {
                        0x0844
                    }
                }
            },
            Style::Deep if self.deep_turn().is_none() => {
                if odd {
                    0x0804
                } else {
                    0x0440
                }
            }
            Style::House if self.house_feel() == super::house::Feel::Hold => 0x0484,
            _ => return 0,
        };
        // A single soft answer may meet an accented hat. An arrival or
        // octave leap at the end of the bar is the bassist's own decision.
        let mut room = pickup & !(self.keys | self.bass | self.bass << 1 | self.bass >> 1);
        let mut accents = 0;
        while room != 0 && (self.bass | accents).count_ones() < 4 {
            let pick = room.isolate_lowest_one();
            accents |= pick;
            room &= !(pick | pick << 1);
        }
        accents
    }

    pub(super) fn inflection(&self, s: u8, c: super::Chord) -> Option<(i32, f32, u8)> {
        let index = (self.bass & ((1 << s) - 1)).count_ones();
        if index == 0 {
            return None;
        }
        match self.style {
            Style::Deep if index == 1 && self.age.is_multiple_of(2) => Some((
                if self.program.motif & 1 == 0 {
                    c.support
                } else {
                    c.guide
                },
                0.79,
                12,
            )),
            Style::House if self.house_feel() == super::house::Feel::Hold && index == 1 => {
                Some((c.support, 0.81, 14))
            }
            Style::House if s < 13 && index == 1 + self.program.motif as u32 % 2 => {
                Some((c.bass + 12, 0.84, 13))
            }
            Style::Dub if self.age % 4 < 2 && s < 12 => Some((c.bass, 0.73, 6)),
            _ => None,
        }
    }
}
