//! A cold start has no outgoing deck. Develop the actual record's material
//! into a four-bar introduction. Never apply this over a segue or a return
//! from another score. Every mask goes through the regular voicing, phrasing,
//! hand coordination, motif memory and kit playback.
use super::{Form, Track, sequence::Sequence};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entrance {
    Echo,
    Low,
    Lift,
    Hands,
    Direct,
    Clave,
    Wide,
    Step,
}

impl Entrance {
    pub fn new(seed: u32) -> Self {
        use Entrance::*;
        [Echo, Low, Lift, Hands, Direct, Clave, Wide, Step][(seed >> 8 & 7) as usize]
    }

    pub fn write(self, tr: &mut Track, form: &mut Form) {
        use Entrance::*;
        let bar = tr.age;
        let left = u16::isolate_lowest_one;
        let lead = left(tr.keys);
        let tail = tr.keys ^ lead;
        let top = left(tail);
        let bar_two = bar == 1;
        let space = (4 - bar) as f32 * 0.25;
        // Shorten, anticipate or sustain the written line. Derive the
        // answer from this track, so it can still be heard after the intro.
        let (low, high) = match self {
            Direct => return,
            Echo => {
                form.filter -= 0.14 * space;
                form.gate += 0.3 * space;
                if bar == 0 {
                    // A low downbeat and a late stab spell the meter
                    // even when the first kick is more than a bar away.
                    form.strength *= 0.82;
                    ((tr.bass & 0xff80) | 1, 0x8 | (tr.keys & 0xfc00))
                } else if bar_two {
                    (tr.bass & 0x7ffe, lead | (tail & 0xf000))
                } else {
                    return;
                }
            }
            Low => {
                form.filter -= 0.21 * space;
                if bar < 2 {
                    let answer = if bar_two {
                        lead | top
                    } else {
                        left(tr.keys & 0xff00)
                    };
                    (1 | (tr.bass & 0xff80), answer)
                } else if bar == 2 {
                    (tr.bass, lead | top)
                } else {
                    return;
                }
            }
            Lift => {
                form.filter += 0.17 * space;
                form.gate -= 0.27 * space;
                if bar < 2 {
                    let upbeat = if bar_two { 0x204 } else { 0x21 };
                    ((tr.bass & 0xff00) | 0x40, upbeat | left(tr.keys & 0xf800))
                } else {
                    return;
                }
            }
            Hands => {
                form.gate -= 0.30 * space;
                if bar < 2 {
                    (tr.bass & 0x3fff, if bar_two { lead | top } else { lead })
                } else {
                    return;
                }
            }
            Clave => {
                form.filter += 0.09 * space;
                if bar < 2 {
                    let broken = if bar_two { 0x2424 } else { 0x1244 };
                    (broken, (tr.keys & !broken & 0xfff0) | 1)
                } else {
                    return;
                }
            }
            Wide => {
                form.filter -= 0.09 * space;
                form.gate += 0.69 * space;
                if bar < 2 {
                    form.sustain = if bar_two { 8 } else { 16 };
                    (
                        if bar_two {
                            tr.bass & 0xffc0
                        } else {
                            form.strength *= 0.77;
                            (tr.bass & 0xffc0) | 0x04
                        },
                        if bar_two {
                            lead | top
                        } else {
                            1 | left(tr.keys & 0xf000)
                        },
                    )
                } else {
                    return;
                }
            }
            Step => {
                form.filter -= 0.24 * space;
                if bar < 2 {
                    (tr.bass & 0x0fff, if bar_two { lead | top } else { 0 })
                } else if bar == 2 {
                    (tr.bass, tr.keys & 0x1fff)
                } else {
                    return;
                }
            }
        };
        if high != tr.keys {
            // Preserve contour indices on omissions. New downbeats and
            // broken figures instead spell the first notes of the theme.
            if high & !tr.keys != 0 {
                tr.written = high;
            }
            tr.keys = high;
        }
        tr.bass = low;
        form.response = None;
        form.rest = false;
        form.low_only = high == 0;
    }

    // The first line writes its attacks first. A spacious answer can cross
    // a barline. If the low player already leans on a proposed beat, move
    // that entrance to the other end of the half-bar. Never shift a mix.
    pub fn first_kick(self, seq: &Sequence, style: super::Style) -> u8 {
        use super::Style::*;
        use Entrance::*;
        let freestanding = matches!(style, Dub | Deep);
        let front = (seq.bass | seq.harmony) & 0x0f;
        let dense = (seq.bass | seq.harmony).count_ones() >= 5;
        let beats = match self {
            Direct | Hands | Step => return 0,
            Low if freestanding => {
                if dense {
                    8
                } else {
                    4
                }
            }
            Low => 2,
            Lift => {
                if style == House {
                    1
                } else {
                    2
                }
            }
            Clave => {
                if style == Deep {
                    3
                } else {
                    1
                }
            }
            Echo if freestanding => {
                if seq.harmony.count_ones() > 1 {
                    4
                } else {
                    6
                }
            }
            Echo => 4,
            Wide if freestanding => {
                if seq.bass.count_ones() <= 1 {
                    8
                } else {
                    6
                }
            }
            Wide => 2,
        };
        let occupied = if beats % 4 == 0 {
            front & 1 != 0
        } else {
            seq.bass & (1 << (4 * (beats % 4))) != 0
        };
        let delayed = occupied && !matches!(self, Lift | Clave);
        4 * (beats + if delayed { 2 } else { 0 })
    }
    pub fn drums(self, seq: &mut Sequence, bar: u32) {
        use Entrance::*;
        let i = bar as usize;
        let (kick, hats, clap, hand) = match self {
            Direct => return,
            Echo => ([0, 0x0101, 0x1101, 0x1111], 0x4044, 0x1000, 0),
            Low => ([0x1100, 0x1100, 0x1101, 0x1111], 0x4400, 0, 0),
            Lift => ([0x0100, 0x0111, 0x1111, 0x1111], 0x4444, 0x1010, 0),
            Hands => (
                [0x1111; 4],
                0x0808,
                0,
                if bar == 0 { 0x4244 } else { 0x2402 },
            ),
            Clave => ([0x1000, 0x0101, 0x1111, 0x1111], 0x4040, 0x1000, 0x1041),
            Wide => ([0x0100, 0x0101, 0x0101, 0x1111], 0x4444, 0x1000, 0),
            Step => ([0x1111; 4], 0, 0, 0),
        };
        seq.kick = kick[i];
        if bar < 2 {
            seq.shaker = match self {
                Wide if bar == 1 => 0x2020,
                Echo => 0x0800,
                Step if bar == 1 => 0x8888,
                _ => 0,
            };
            seq.hats = hats;
            seq.clap = clap;
            seq.skins_raw = hand;
            seq.wanted &= if self == Lift || self == Wide && bar == 1 {
                hats
            } else {
                0
            };
        } else if bar == 2 {
            seq.shaker = 0;
            seq.hats |= hats;
            seq.clap &= 0x1000;
        }
    }
}
