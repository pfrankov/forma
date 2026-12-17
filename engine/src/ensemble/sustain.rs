//! Fit a continuous three-part harmony to the portion of each note
//! actually present in this bar. Neither a count of attacks nor a
//! hypothetical keyboard chord is a substitute for the sounding line.
use crate::{
    harmony::{Chord, distance, in_register},
    lane::{Head, Lane},
    rhythm::span,
    trace::Voicing,
};

const LOW: i32 = 46;
const COUNT: usize = (75 - LOW) as usize;
/// A style sets register and preference for common tones. Zero in
/// `last` means that the desk was actually silent.
pub struct Desks {
    pub centres: [i32; 3],
    pub first: [i32; 3],
    pub last: [i32; 3],
    pub keep: i32,
    pub bass: i32,
}

#[derive(Clone, Copy, Default)]
pub struct Presence {
    pub focus: Head,
    pub seconds: f32,
    pub fraction: f32,
    pub tones: u16,
    cost: [i32; COUNT],
    shade: [f32; COUNT],
}

impl<T: Copy> Lane<T> {
    pub fn presence(&self) -> Presence {
        let mut line = Presence::default();
        let mut add = |n: Head, seconds: f32| {
            if seconds <= 0. {
                return;
            }
            if seconds > line.seconds {
                line.focus = n;
                line.seconds = seconds;
            }
            let fraction = seconds / (4. * self.beat);
            line.fraction += fraction;
            line.reserve(n.pitch, seconds / self.beat);
        };
        let previous = self.heard(0);
        if previous.left > 0. {
            add(previous, previous.left.min(self.beat * 4.));
        }
        let mut calls = self.attacks;
        while calls != 0 {
            let at = calls.trailing_zeros() as u8;
            calls &= calls - 1;
            let n = self.head(at);
            let end = span(at, (16 - at) * 2, self.beat, self.swing);
            add(n, n.left.min(end) - n.delay);
        }
        line.fraction = line.fraction.min(1.);
        line
    }
}
impl Presence {
    /// Charge only for the overlap in this harmony. A long-held pitch
    /// has full weight after one beat, a passing note has less.
    pub fn reserve(&mut self, pitch: i32, beats: f32) {
        self.tones |= crate::harmony::bit(pitch);
        let mass = beats.min(1.);
        // One strong held syllable outweighs a short passing tone.
        for d in -2i32..=2 {
            let k = (pitch + d - LOW) as usize;
            if k >= COUNT {
                continue;
            }
            let (cost, shade) = match d.abs() {
                0 => (140., 0.58),
                1 => (174., 0.53),
                _ => (27., 0.28),
            };
            self.cost[k] += (cost * mass).round() as i32;
            self.shade[k] = (self.shade[k] + shade * beats * 0.5).min(shade);
        }
    }
    pub fn price(&self, pitch: i32) -> i32 {
        self.cost[(pitch - LOW) as usize]
    }

    pub fn shade(&self, pitch: i32) -> f32 {
        self.shade[(pitch - LOW) as usize]
    }
    pub fn voices(&self, chord: Chord, next: Chord, desks: Desks) -> Voicing {
        let Desks {
            centres,
            first,
            last,
            keep,
            bass,
        } = desks;
        let mut ranked = Voicing::from_previous(last);
        ranked.top = self.focus.pitch as f32;
        // Enumerating whole triples avoids octaves that displace a third
        // and the arbitrarily high fallback of a greedy upper voice.
        let anchors = chord.anchors();
        for &a in &anchors {
            let l = in_register(a, LOW.max(bass + 8));
            for &b in &anchors {
                let m = in_register(b, 54.max(l + 3));
                if m - l > 12 {
                    continue;
                }
                for &c in &anchors {
                    let u = in_register(c, 60.max(m + 3));
                    if u > 74 || u - m > 12 {
                        continue;
                    }
                    let trio = [l, m, u];
                    let mut cost = 0;
                    // With the third distinct pitch in the melody we can
                    // keep two oscillators running and move only one into
                    // the octave. Do not triple a bass or double a second.
                    if let Some((p, q)) = [(l, m), (l, u), (m, u)]
                        .into_iter()
                        .find(|(p, q)| distance(*p, *q) == 0)
                    {
                        let filled = self.focus.pitch > 0
                            && chord.contains(self.focus.pitch)
                            && trio.iter().all(|&n| distance(n, self.focus.pitch) != 0);
                        if q - p != 12
                            || (bass != 0 && distance(p, bass) == 0)
                            || distance(p, chord.color) == 0
                            // Once the key lifts, return the missing
                            // voice even if the harmony hasn't changed.
                            || !filled
                            || trio.iter().filter(|n| last.contains(n)).count() < 2
                        {
                            continue;
                        }
                        cost += 15;
                    }
                    for (k, p) in trio.into_iter().enumerate() {
                        let from = if last[k] == 0 { first[k] } else { last[k] };
                        cost += 2 * (p - centres[k]).abs() + 2 * (p - from).abs();
                        if last.contains(&p) {
                            cost -= keep;
                        }
                        if next.contains(p) {
                            cost -= 4;
                        }
                        cost += self.price(p);
                        // A passing second can resolve over the same
                        // bow. Give a long key its own space to ring.
                        if self.focus.pitch.abs_diff(p) == 2 {
                            cost += (36. * (self.seconds / 2.).min(1.)) as i32;
                        }
                    }
                    if !trio.iter().any(|&n| distance(n, chord.guide) == 0) {
                        cost += 12;
                    }
                    ranked.offer(trio, cost);
                }
            }
        }
        debug_assert!(ranked.count > 0.);
        ranked
    }
}
