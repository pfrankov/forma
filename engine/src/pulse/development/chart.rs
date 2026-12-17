//! Derive the planned attacks of both hands from the phrase. The
//! two decks have their own shared transition, scored when the cue lands.
use super::{Action, Bar, Ground, Line, Role, Track};
use crate::direction::Decision;

impl Track {
    pub(in crate::pulse) fn plan_parts(
        mut self,
        age: u32,
        bars: [Line; 4],
        decision: Decision,
    ) -> [Bar; 4] {
        self.phrase = bars;
        self.path = [decision; 2];
        std::array::from_fn(|i| {
            self.age = age + i as u32;
            self.moment = self.map.at(self.age);
            if self.development.ground == Ground::Pedal {
                Bar::Pedal(self.development.pedal(self.moment, decision.action))
            } else {
                Bar::Hands([melody_mask(self), arpeggio(self)])
            }
        })
    }

    pub(super) fn outline(self) -> [f32; 4] {
        std::array::from_fn(|i| {
            let [keys, second] = self.parts[i].parts();
            // A silence in the main voice need not be an empty bar.
            if self.development.ground == Ground::Pedal && second != 0 {
                7.
            } else if self.development.ground == Ground::Changes && second != 0 {
                6.
            } else if keys == 0 {
                if second == 0 { 4. } else { 5. }
            } else if keys.count_ones() == 1 {
                3.
            } else if self.phrase[i] == Line::Reply {
                2.
            } else {
                1.
            }
        })
    }
}

// The first two bars of each question survive a change of orchestration.
// A cadence can occupy the offbeat preceding a longer silence.
fn phrase(tr: Track, solo: bool) -> u16 {
    let d = tr.development;
    let m = tr.moment;
    let position = (d.pattern % 4) as usize;
    if solo && d.ground == Ground::Changes {
        let cycle = m.offset / 8;
        let turn = (position + usize::from((m.offset % 8 >= 4) as u8) + usize::from(cycle / 2)) % 4;
        let mut mask: u16 = match tr.line() {
            Line::Statement => [0x14e4, 0x14b2, 0x0a59, 0x1256][turn],
            Line::Reply => [0x0a48, 0x1512, 0x05a2, 0x1350][turn],
            Line::Hold => [0x0422, 0x0101, 0x00a4, 0x0c82][turn],
            _ => 0,
        };
        if jazz_window(tr)
            && cycle.is_multiple_of(2)
            && tr.line() == Line::Statement
            && mask.count_ones() >= 5
        {
            // Let the destination of the run sing. Keep the last
            // inflection, but spend the preceding onset on the breath.
            let penultimate = (mask & !(1 << mask.ilog2())).ilog2();
            mask &= !(1 << penultimate);
        }
        if cycle % 2 == 1 && tr.line() == Line::Reply {
            mask |= 1 << 14;
        }
        if m.offset % 8 == 7 {
            mask &= 0x00ff;
        }
        return mask;
    }
    match tr.line() {
        Line::Rhythm => 0,
        Line::Passage => {
            if m.offset.is_multiple_of(2) {
                4
            } else {
                0
            }
        }
        Line::Statement if solo => [0x0524, 0x0249, 0x0292, 0x0892][position],
        Line::Reply if solo => [0x0248, 0x0522, 0x0489, 0x0944][position],
        Line::Hold if solo => [0x0101, 0x0084, 0x0042, 0x0201][position],
        // In the echo piece the direct voice shares the plucked
        // eighths. The intervening sixteenths belong to the return.
        Line::Statement => [0x0041, 0x0104, 0x0401, 0x0041][position],
        Line::Reply => [0x0104, 0x0044, 0x0404, 0x0101][position],
        Line::Hold => [0x0004, 0x0040, 0x0001, 0x0010][position],
    }
}

fn melody_mask(tr: Track) -> u16 {
    use Ground::*;
    use Role::*;
    let now = tr.moment;
    let d = tr.development;
    let j = usize::from(d.pattern % 4);
    let pos = now.offset % 8;
    if d.ground == Changes && now.role == Response && now.offset >= 8 {
        // A long off-beat chord is answered by two shorter grips.
        // Leave the last downbeat free for the approaching right hand.
        return match pos {
            0 | 4 => [2, 4, 1, 8][j],
            1 if now.offset >= 16 => 0x0040,
            2 => 0x0420,
            3 | 6 => [4, 8, 2, 4][j],
            5 => 0x0080,
            _ => 0,
        };
    }
    if d.ground == Changes && now.role == Space {
        // Thin the last response down to drums. After a two-beat
        // breath the piano alone anticipates the contour of the head.
        return match now.left {
            1 => [0x6a00, 0x6900, 0x5200, 0x5500][j],
            6 => 0x0004,
            8 => 0x0002,
            _ => 0,
        };
    }
    if d.ground == Changes && now.role == Suspend && now.left <= 4 {
        // The piano reveals the upper structure in the break. On the
        // last bar the hands breathe and give the pickup to one voice.
        return [0x5400, 0x0002, 0x0420, 0x0104][(now.left - 1) as usize];
    }
    if now.role == Suspend && now.left <= 4 {
        return 0;
    }
    match d.ground {
        Figure => {
            if now.role == Theme || now.role == Close && now.left < 5 {
                0
            } else if matches!(now.role, Response | Rise)
                && (now.role == Response || now.offset < 16)
            {
                // Long low swells. The early answer is only a fragment of
                // the later tune, with one separate breath every two bars.
                if pos.is_multiple_of(2) {
                    if now.offset == 0 && now.role == Response {
                        0
                    } else {
                        1
                    }
                } else if now.left == 1 || pos == 5 {
                    0
                } else if pos == 3 && now.offset >= 8 {
                    // Two quarters or two eighths. Keep the sustained
                    // voice on the ostinato, away from its sixteenth echo.
                    if j.is_multiple_of(2) { 0x1100 } else { 0x5000 }
                } else {
                    // The response begins on beat four. Its duration is
                    // fitted to the next downbeat by the melody writer.
                    0x1000
                }
            } else if now.role == Space && now.left <= 3 {
                0
            } else {
                phrase(tr, false)
            }
        }
        Pedal => unreachable!(),
        Changes => {
            let grips = [0x0102u16, 0x0084, 0x0202, 0x0042][j];
            if jazz_window(tr) {
                // Shell chords under the wind. The right hand will
                // reserve its first attack, even when it is a downbeat.
                if phrase(tr, true) == 0 {
                    if pos == 7 { 0 } else { [4, 8, 1, 4][j] }
                } else if pos.is_multiple_of(2) {
                    let solo = phrase(tr, true);
                    let choice = [0, 2, 4, 6].into_iter().find(|s| solo & (1 << s) == 0);
                    choice.map_or(0, |s| 1 << s)
                } else {
                    0
                }
            } else if now.role == Rise && now.offset < 16
                || now.role == Crest && now.offset < 24
                || now.role == Recall && now.offset < 16
            {
                phrase(tr, true)
            } else if now.role == Close && now.left <= 8 && now.left != 1
                || tr.line() == Line::Rhythm && now.role != Theme
            {
                0
            } else if now.role == Theme && pos % 4 == 2 {
                // The answer keeps the first grip and delays the
                // second until just before the following downbeat.
                grips.isolate_lowest_one() | (1 << (13 + d.voicing % 2))
            } else if now.role == Theme && pos % 4 == 3 {
                0
            } else if pos.is_multiple_of(2) {
                grips
            } else {
                [0x0008, 0x0040, 0x0004, 0x0001][j]
            }
        }
        Cell => unreachable!(),
    }
}

pub(super) fn jazz_window(tr: Track) -> bool {
    let m = tr.moment;
    match m.role {
        Role::Rise => m.offset >= 16,
        Role::Suspend => m.left > 4,
        Role::Recall => m.offset >= 16 && m.left > 8,
        _ => false,
    }
}

pub(super) fn crossfade(tr: Track) -> u16 {
    match tr.development.ground {
        Ground::Changes | Ground::Cell | Ground::Pedal => 0,
        Ground::Figure => 0x1515,
    }
}

fn arpeggio(tr: Track) -> u16 {
    use Role::*;
    let m = tr.moment;
    let eighth = 0x5555;
    let tail = m.left == 1 && matches!(m.role, Suspend | Space);
    let v = tr.development.pattern;
    match tr.development.ground {
        Ground::Figure => {
            if tail {
                return 0x5555;
            }
            if m.role == Theme {
                // The echo continues through holes in the unaccompanied
                // eighths. Thin the last answer before the bass arrives.
                let reply = if v.is_multiple_of(2) { 0x4511 } else { 0x1505 };
                return match m.offset % 8 {
                    1 | 5 => reply,
                    3 => 0x0115,
                    7 => 0x0405,
                    _ => eighth,
                };
            }
            let breath = tr.direction().action == Action::Space && m.offset % 4 == 3;
            if breath {
                0x0515
            } else if m.offset % 8 == 7 {
                eighth & !(1 << (8 + 2 * (v % 3)))
            } else if m.offset % 4 == 1 || m.offset % 4 == 3 {
                // An echo lands between two eighths. Leave the direct
                // stroke after it free, later in the answer than the call.
                let place = if m.offset % 4 == 1 { 6 } else { 12 };
                eighth & !(1 << place)
            } else if v >= 6 && m.offset % 4 == 2 {
                0x5155
            } else {
                eighth
            }
        }
        Ground::Pedal => unreachable!(),
        Ground::Changes => {
            if jazz_window(tr) {
                phrase(tr, true)
            } else {
                0
            }
        }
        _ => unreachable!(),
    }
}
