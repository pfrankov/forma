//! Select a line on a given chord, before giving it to an instrument.
//! Each Rank includes the actual downstream cost used to choose its pitch.
use crate::{decision::Rule, harmony::Chord, trace::Rank};
const FIRST: i32 = 47;
const COUNT: usize = 32;

#[inline]
fn price(previous: i32, n: i32, wanted: i32, goal: i32) -> i32 {
    let d = n - previous;
    let direction = if d.signum() == wanted.signum() {
        0
    } else if d == 0 || wanted == 0 {
        14
    } else {
        24
    };
    3 * (n - goal).abs() + 4 * (d - wanted).abs() + direction + 28 * (d.abs() - 7).max(0)
}

// A club reply may already have a pivot. A sung phrase enters from
// its last *performed* note and has no written interval before its head.
#[derive(Clone, Copy)]
pub(crate) enum Start {
    Voice,
    Pivot { original: i32, reflect: bool },
}

fn entry(previous: i32, n: i32, goal: i32) -> i32 {
    let jump = if previous == 0 {
        0
    } else {
        (n - previous).abs()
    };
    5 * (n - goal).abs()
        + jump
        + 18 * (jump - 7).max(0)
        + 17 * i32::from(n == previous && n != goal)
}

pub(crate) fn exit(n: i32, landing: i32) -> i32 {
    if landing == 0 {
        0
    } else {
        34 * ((n - landing).abs() - 6).max(0)
    }
}

/// Last note of a planned gesture. A held ending may have several
/// legal common tones, distinct from the next attack's single target.
#[derive(Default, Clone, Copy)]
pub(crate) struct Ending {
    pub target: i32,
    pub hold: u16,
}
impl Ending {
    fn cost(self, n: i32, start: Start) -> i32 {
        let movement = exit(n, self.target);
        let arrival = match start {
            Start::Pivot { .. } => movement,
            Start::Voice => movement / 2,
        };
        let breaks_hold = self.hold != 0 && self.hold & crate::harmony::bit(n) == 0;
        arrival + 36 * i32::from(breaks_hold)
    }
}

/// Keep every written rest. Walk the available tones backwards first,
/// then choose a note with its actual predecessor and cheapest suffix.
/// Upper bound is 16 slots by 32 MIDI keys. No allocation or recursion.
pub(crate) fn plan<const N: usize>(
    c: Chord,
    range: std::ops::RangeInclusive<i32>,
    prior: i32,
    start: Start,
    mut notes: [u8; N],
    end: Ending,
) -> [Rank; N] {
    let (low, high) = range.into_inner();
    debug_assert!(N <= 16 && low >= FIRST && high < FIRST + COUNT as i32);
    let (original, reflect, axis) = match start {
        Start::Voice => (0, false, 0),
        Start::Pivot { original, reflect } => (original, reflect, (prior - original).clamp(-4, 4)),
    };
    let interval = |a: i32, b: i32| match start {
        Start::Voice => (b - a).clamp(-7, 7),
        Start::Pivot { .. } => b - a,
    };
    let motion_cost = |previous: i32, n: i32, wanted: i32, goal: i32| {
        let collapse = n == previous && wanted != 0 && matches!(start, Start::Voice);
        price(previous, n, wanted, goal) + 16 * i32::from(collapse)
    };
    let mut chord_tones = [0; COUNT];
    let mut n = 0;
    for p in low..=high {
        if c.contains(p) {
            chord_tones[n] = p;
            n += 1;
        }
    }
    let allowed = &chord_tones[..n];
    let source_notes = notes;
    if reflect {
        for v in notes.iter_mut().filter(|x| **x > 0) {
            *v = (2 * original - i32::from(*v)) as u8;
        }
    }
    let mut future = [[0; COUNT]; N];
    let mut next: Option<usize> = None;
    for i in (0..N).rev() {
        let source = i32::from(notes[i]);
        if source == 0 {
            continue;
        }
        if let Some(j) = next {
            let to = i32::from(notes[j]);
            for &last in allowed {
                let mut best = i32::MAX;
                for &pitch in allowed {
                    let total = motion_cost(last, pitch, interval(source, to), to + axis)
                        + future[j][(pitch - FIRST) as usize];
                    best = best.min(total);
                }
                future[i][(last - FIRST) as usize] = best;
            }
        } else {
            for &last in allowed {
                future[i][(last - FIRST) as usize] = end.cost(last, start);
            }
        }
        next = Some(i);
    }
    let final_step = notes.iter().rposition(|&n| n != 0);
    let mut path = [Rank::default(); N];
    let (mut prev, mut old) = (prior, original);
    for i in 0..N {
        let src = i32::from(notes[i]);
        if src == 0 {
            continue;
        }
        let goal = src + axis;
        let follow = |p: i32| future[i][(p - FIRST) as usize];
        let rule = match start {
            Start::Voice if old == 0 => Rule::Entry,
            Start::Voice => Rule::Motion,
            Start::Pivot { reflect: true, .. } => Rule::Reflection,
            Start::Pivot { .. } => Rule::Contour,
        };
        let movement = if old == 0 { 0 } else { interval(old, src) };
        let mut rank =
            Rank::search(rule, low..=high, goal, prev).select(c, Default::default(), |p| {
                let local = if old == 0 {
                    entry(prev, p, goal)
                } else {
                    motion_cost(prev, p, movement, goal)
                };
                local + follow(p)
            });
        rank.original = source_notes[i] as f32;
        rank.landing = end.target as f32;
        if Some(i) == final_step {
            rank.hold = end.hold as f32;
        }
        rank.interval = movement as f32;
        rank.remaining = follow(rank.note()) as f32;
        path[i] = rank;
        prev = rank.note();
        old = src;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_notes_choose_the_best_whole_path_including_the_exit() {
        let chord = Chord {
            bass: 38,
            guide: 53,
            support: 57,
            color: 60,
            mask: 565,
        };
        let mut phrase = [0; 16];
        phrase[3] = 65;
        phrase[12] = 62;
        for mirror in [false, true] {
            let (x, y) = if mirror { (69, 72) } else { (65, 62) };
            let cost = |a: i32, b: i32| {
                price(65, a, x - 67, x - 2)
                    + price(a, b, y - x, y - 2)
                    + 34 * ((b - 65).abs() - 6).max(0)
            };
            let mut all = Vec::new();
            for a in 52..=76 {
                for b in 52..=76 {
                    if chord.contains(a) && chord.contains(b) {
                        all.push((cost(a, b), a, b));
                    }
                }
            }
            all.sort();
            let answer = plan(
                chord,
                52..=76,
                65,
                Start::Pivot {
                    original: 67,
                    reflect: mirror,
                },
                phrase,
                Ending {
                    target: 65,
                    hold: 0,
                },
            );
            let (a, b) = (answer[3], answer[12]);
            assert_eq!((a.price as i32, a.note(), b.note()), all[0]);
            assert_eq!(a.remaining, b.price);
            assert_eq!((a.original, b.original), (65., 62.));
            assert_eq!(b.previous, a.pitch);
            assert!(
                answer
                    .iter()
                    .enumerate()
                    .all(|(i, r)| (r.kind == 0.) == (phrase[i] == 0))
            );
        }
    }
}
