//! Pick one place for tension inside a four-bar question and answer.
//! Hold an existing weak note through the beat, or anticipate a chord
//! by one sixteenth. The kick and the other hand keep the original metre.
use super::{Form, Style, Track};
use crate::{
    direction::Action,
    rhythm::{Art, Gate, Value, fit, gap},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hand {
    Low,
    High,
}
#[derive(Debug, Clone, Copy)]
pub(super) struct Accent {
    pub hand: Hand,
    pub at: u8,
    pub beat: u8,
    pub moved: bool,
    pub resolve: u8,
}

fn last_hit(bits: u16) -> u8 {
    if bits == 0 {
        16
    } else {
        15 - bits.leading_zeros() as u8
    }
}

impl Accent {
    fn new(hand: Hand, at: u8, line: u16, moved: bool) -> Self {
        let beat = (at / 4 + 1) * 4;
        let resolve = at + gap(line, at);
        Self {
            hand,
            at,
            beat,
            moved,
            resolve,
        }
    }

    pub fn choose(tr: &mut Track, form: Form, blending: bool, can_shift: bool) -> Option<Self> {
        use Action::*;
        use Hand::*;
        use Style::*;
        if blending || form.low_only || tr.direction().action == Space {
            return None;
        }
        let action = tr.direction().action;
        let pair = tr.age % 4;
        let dense = matches!(tr.style, Deep | House);
        let voice = tr.program.motif as u32;
        // Leave the call and the final cadence grounded. The same answer
        // recurs within a record until the arrangement changes direction.
        let answer = 1 + (voice + tr.program.rhythm as u32) % 2;
        let across_bar = dense && tr.age % 8 == 6 && action != Return;
        if !across_bar
            && pair != answer
            && !(dense && pair == 3 && action == Lift && tr.age % 8 != 7)
        {
            return None;
        }
        let line = form.attacks(tr);
        // Reserve the shifted chord before the second hand and hats plan
        // their notes. Never displace an opening remembered by the set.
        if !across_bar
            && can_shift
            && form.response.is_none()
            && matches!(tr.style, House | Deep | Minimal)
            && matches!(action, Answer | Lift | State)
        {
            for beat in [8, 12, 4] {
                let at = beat - 1;
                let bit = 1 << beat;
                if line & bit != 0
                    && line & (bit >> 1 | bit >> 2 | bit << 1) == 0
                    && tr.bass & (bit >> 1) == 0
                {
                    tr.keys = (tr.keys ^ bit) | (bit >> 1);
                    tr.written = (tr.written & !bit) | (bit >> 1);
                    return Some(Self::new(High, at, tr.keys, true));
                }
            }
        }
        let prefer = match tr.style {
            Minimal if action != Answer => High,
            Dub => Low,
            _ if (voice + tr.age / 4).is_multiple_of(2) => High,
            _ => Low,
        };
        let target = [8, 12, 4, 8][((tr.age / 8 + voice) % 4) as usize];
        let mut best = None;
        let mut cost = i32::MAX;
        for hand in [High, Low] {
            let (mask, other) = if hand == High {
                (line, tr.bass)
            } else {
                (tr.bass, line)
            };
            for at in [2u8, 3, 6, 7, 10, 11, 14, 15] {
                if mask & (1 << at) == 0 {
                    continue;
                }
                let beat = (at / 4 + 1) * 4;
                if across_bar && answer != pair && beat != 16 {
                    continue;
                }
                // A pickup may cross into the last bar of the phrase.
                // Tresillo can already have a new bass on its downbeat.
                if beat == 16
                    && (hand != Low
                        || !across_bar
                        || at + gap(mask, at) < 16
                        || tr.cell_masks[0] & 1 != 0)
                {
                    continue;
                }
                let room = if beat == 16 { 17 - at } else { gap(mask, at) };
                if at + room <= beat {
                    continue;
                }
                let occupied = other & (1 << at) != 0;
                let score = 4 * i32::from(hand != prefer)
                    + 5 * i32::from(occupied)
                    + (i32::from(beat) - target).abs() / 4
                    + 2 * i32::from(at + room == beat + 1)
                    + i32::from(at.is_multiple_of(2) != tr.program.rhythm.is_multiple_of(2))
                    - 7 * i32::from(beat == 16);
                if score < cost {
                    best = Some(Self::new(hand, at, mask, false));
                    cost = score;
                }
            }
        }
        best
    }
}

pub(super) struct Part {
    pub value: Value,
    pub weight: f32,
    touch: f32,
}
impl Part {
    pub fn play(&self, s: u8, beat: f32, swing: f32) -> Gate {
        self.value.play(s, beat, swing, self.touch)
    }
    fn sync(a: Accent, room: u8) -> Self {
        let lead = a.beat - a.at;
        let width = if a.beat == 16 {
            2 * (lead + 1)
        } else if lead == 1 && room <= 3 {
            4
        } else if room >= 5 && a.hand == Hand::High {
            8
        } else {
            6
        };
        Self {
            value: Value::sync(a.at, width),
            weight: if a.hand == Hand::High { 1.03 } else { 1.10 },
            touch: if a.beat == 16 { 0.88 } else { 0.91 },
        }
    }
    pub fn keys(tr: Track, form: Form, mask: u16, at: u8, accent: Option<Accent>) -> Self {
        use Art::*;
        use Style::*;
        let beat = tr.age % 4;
        let index = (mask & ((1 << at) - 1)).count_ones() as usize;
        let room = gap(mask, at);
        let accent = accent.filter(|a| a.hand == Hand::High);
        if let Some(a) = accent
            && at == a.at
        {
            return Self::sync(a, room);
        }
        let returning = accent.is_some_and(|a| at == a.resolve);
        let final_note = last_hit(mask) == at;
        let closed = tr.age % 8 == 7;
        let answer = form.response.is_some_and(|r| r.at == at);
        use super::subject::Method::*;
        let ending = final_note && (closed || beat % 2 == 1);
        let first = index == 0;
        let width = match tr.subject.method {
            Pedal if first => 16,
            Arch if !final_note => 16,
            Period if first => 12,
            Riff if !final_note => 10,
            _ if final_note && (closed || beat == 3) => 12,
            _ => 8,
        };
        let wanted = if answer {
            if closed { 10 } else { 8 }
        } else if tr.direction().action == Action::Space {
            16
        } else {
            match tr.style {
                Minimal => match tr.subject.method {
                    Pedal => {
                        if tr.moment.pressure > 0.68 {
                            8
                        } else {
                            12
                        }
                    }
                    Period if first => 16,
                    Riff if !first && !final_note => 6,
                    _ => width,
                },
                Deep => {
                    if first {
                        width.max(12)
                    } else {
                        width
                    }
                }
                Dub => {
                    if first && (tr.subject.method == Pedal || beat == 2) {
                        12
                    } else if first {
                        8
                    } else {
                        6
                    }
                }
                House => tr
                    .house_feel()
                    .keyboard_length(first, final_note, beat)
                    .max(width.min(8)),
            }
        };
        let length = if first {
            wanted.max(form.sustain)
        } else {
            wanted
        };
        // Keep 5/16 and 7/16 when a phrase needs them. Snapping those
        // to a shorter conventional value used to cut a hole in the line.
        let bound = tr.style != Dub && !final_note && room * 2 <= length;
        let width = if bound {
            room * 2
        } else {
            fit(length, room * 2)
        };
        let art = if returning {
            Resolution
        } else if ending {
            Landing
        } else if width <= 2 {
            Short
        } else {
            Line
        };
        // Notes inside a gesture touch. At a cadence, lift the hand and
        // leave the release, or the dub return, to bridge the actual pause.
        let touch = if bound {
            0.995
        } else if tr.style == Dub {
            0.86
        } else if ending {
            0.91
        } else {
            0.96
        };
        let touch = touch * (0.84 + 0.16 * form.gate.clamp(0.6, 1.));
        let weight = if returning {
            0.88
        } else if ending {
            0.91
        } else if width == 1 {
            0.83
        } else {
            1.
        };
        Self {
            value: Value::new(width, art),
            weight,
            touch,
        }
    }

    pub fn bass(tr: Track, at: u8, weight: f32, accent: Option<Accent>, low_only: bool) -> Self {
        let room = gap(tr.bass, at);
        let accent = accent.filter(|a| a.hand == Hand::Low);
        if let Some(a) = accent
            && a.at == at
        {
            return Self::sync(a, room);
        }
        let first = tr.bass & ((1 << at) - 1) == 0;
        let returning = accent.is_some_and(|a| a.resolve == at);
        let pickup = at >= 13 && tr.age % 2 == 1;
        let connected = matches!(tr.style, Style::Deep | Style::House);
        // The last muted pickup can be only half a sixteenth. A
        // long key or an answering voice never turns into a click.
        let wanted = if pickup {
            if !connected && room == 1 && !first && tr.style == Style::Minimal {
                1
            } else {
                2
            }
        } else if !low_only && tr.style == Style::Dub {
            if first { 16 } else { 8 }
        } else if !low_only && tr.style == Style::Deep {
            if (tr.deep_turn().is_some() || first && room >= 8) && !pickup && room >= 6 {
                // Sustain the bass through the space left by a single
                // kick. There is no free-running bed under the pause.
                (room * 2).min(24)
            } else if first {
                12
            } else if weight > 0.8 {
                8
            } else {
                4
            }
        } else if !low_only && tr.style == Style::House {
            tr.house_feel().bass_length(first, weight > 0.8)
        } else if low_only {
            if first { 6 } else { 4 }
        } else {
            use super::subject::Method::*;
            match tr.subject.method {
                Pedal => {
                    if first {
                        4
                    } else {
                        3
                    }
                }
                Period => {
                    if first {
                        6
                    } else {
                        4
                    }
                }
                Riff if at % 4 == 2 => 4,
                Arch | Riff if !first => {
                    if weight < 0.74 {
                        2
                    } else {
                        4
                    }
                }
                _ => 6,
            }
        };
        let units = fit(wanted, room * 2);
        let art = if returning {
            Art::Resolution
        } else if pickup {
            Art::Pickup
        } else if units <= 2 {
            Art::Short
        } else {
            Art::Line
        };
        let touch = if returning {
            0.78
        } else if connected {
            0.93
        } else {
            0.88
        };
        Self {
            value: Value::new(units, art),
            touch,
            weight: if returning { 0.93 } else { 1. },
        }
    }
}
