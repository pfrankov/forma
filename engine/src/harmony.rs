//! A small tonal grammar. Scale membership and chord membership are
//! distinct. An upper voice may colour a chord but must leave its core clear.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Still,
    Sleep,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub bass: i32,
    pub guide: i32,
    pub support: i32,
    pub color: i32,
    pub mask: u16,
}

/// Neighbours one semitone away from a held note in the *same* octave.
/// Bits are absolute pitches in the playable register, not pitch classes.
#[derive(Default, Clone, Copy)]
pub struct Spacing(u64);
impl Spacing {
    pub fn add(&mut self, note: i32) {
        debug_assert!((33..=94).contains(&note));
        self.0 |= 5 << (note - 33);
    }
    /// A second independent line must also avoid the exact unison.
    /// Inside one chord add() still permits deliberate doubling.
    pub fn reserve(&mut self, note: i32) {
        self.add(note);
        self.exclude(note);
    }
    /// Preserve genuine octaves but not the minor second against any
    /// of their partials. The first represented bit is MIDI 32.
    pub fn avoid_neighbours(&mut self, note: i32) {
        // One bit every twelve pitches, starting at MIDI 32.
        let octaves = 0x1001_0010_0100_1001_u64;
        for n in [note - 1, note + 1] {
            self.0 |= octaves << (n - 32).rem_euclid(12);
        }
    }
    /// The first few harmonics of a bass note need room. A short
    /// pickup can happen after the keyboard attack and before release.
    pub fn bass(&mut self, note: i32) {
        self.avoid_neighbours(note);
        let floor = (note + 5 - 32).clamp(0, 63);
        self.0 |= (1_u64 << floor) - 1;
    }
    pub fn exclude(&mut self, note: i32) {
        debug_assert!((32..=95).contains(&note));
        self.0 |= 1 << (note - 32);
    }
    pub fn union(&mut self, other: Self) {
        self.0 |= other.0;
    }
    pub fn clear(self, pitch: i32) -> bool {
        debug_assert!((32..=95).contains(&pitch));
        self.0 & (1 << (pitch - 32)) == 0
    }
    /// Keep a separate accompaniment clear of sustained dissonances an
    /// octave away. This restriction never affects voicing within a chord.
    pub fn across_octaves(self) -> Self {
        Self(self.0 | self.0 << 12 | self.0 >> 12 | self.0 << 24 | self.0 >> 24)
    }
}

pub fn bit(midi: i32) -> u16 {
    1 << midi.rem_euclid(12)
}
pub fn distance(a: i32, b: i32) -> i32 {
    let d = (a - b).rem_euclid(12);
    d.min(12 - d)
}
pub fn in_register(pitch: i32, base: i32) -> i32 {
    base + (pitch - base).rem_euclid(12)
}
impl Chord {
    pub fn new(key: i32, degree: usize, shade: bool) -> Self {
        // Root, guide, support and a diatonic extension. For sleep, avoid
        // leading tones and use a stable fifth instead of a dominant seventh.
        let tones = match degree {
            0 => [0, 4, 7, if shade { 9 } else { 2 }],
            1 => [2, 5, 9, 0],
            2 => [4, 7, if shade { 9 } else { 11 }, 2],
            3 => [5, 9, 0, if shade { 2 } else { 7 }],
            4 => [7, 0, 2, 9],
            5 => [9, 0, 4, if shade { 7 } else { 2 }],
            _ => unreachable!(),
        }
        .map(|x| x + key);
        let mask = tones.into_iter().fold(0, |m, p| m | bit(p));
        let bass = in_register(tones[0], 35);
        Self {
            bass,
            guide: tones[1],
            support: tones[2],
            color: tones[3],
            mask,
        }
    }
    pub fn contains(self, pitch: i32) -> bool {
        self.mask & bit(pitch) != 0
    }
    pub fn anchors(self) -> [i32; 4] {
        [self.guide, self.support, self.color, self.bass]
    }

    // Search inversions as whole chords, not three separate walks. Prefer
    // retaining pitches and moving just one inner voice under a held melody.
    pub fn voicing(
        self,
        previous: [i32; 3],
        top: i32,
        bass: i32,
        line: &crate::ensemble::Presence,
    ) -> ([i32; 3], crate::trace::Voicing) {
        let mut out = [0; 3];
        let mut decision = crate::trace::Voicing::from_previous(previous);
        decision.top = top as f32;
        let members = self.anchors();
        for (i, &a) in members.iter().enumerate() {
            let lo = in_register(a, 47.max(bass + 10));
            for (j, &b) in members.iter().enumerate() {
                if j == i {
                    continue;
                }
                // Close the lower two fingers to a minor third above
                // D3 if the solo needs their upper octave. It is still
                // a last choice against the usual open spacing.
                let mid = in_register(b, lo + if lo >= 50 { 3 } else { 4 });
                if mid - lo > 11 {
                    continue;
                }
                for (k, &c) in members.iter().enumerate() {
                    if k == i || k == j {
                        continue;
                    }
                    // A sustained guide tone in the melody can define
                    // the chord by itself. The strings may omit its double.
                    let omitted = i != 0 && j != 0 && k != 0;
                    if omitted && line.tones & bit(self.guide) == 0 {
                        continue;
                    }
                    let hi = in_register(c, mid + 3);
                    if hi > 73 || hi - mid > 10 {
                        continue;
                    }
                    let notes = [lo, mid, hi];
                    // A sub-bass normally leaves a wide opening under
                    // the chord. Let it narrow to accommodate a real
                    // solo pitch, while keeping the actual bass clear.
                    let mut cost = 5 * (self.bass + 10 - lo).max(0)
                        + 21 * i32::from(omitted)
                        + 16 * i32::from(mid - lo == 3);
                    for (x, (&p, q)) in notes.iter().zip(previous).enumerate() {
                        cost += line.price(p);
                        let d = (p - q).abs();
                        cost += d * 3 + d.saturating_sub(5).max(0) * 4;
                        if d == 0 {
                            cost -= 5
                        }
                        if p == top {
                            cost += 7
                        }
                        if p >= top && x == 2 {
                            cost += (p - top + 1) * 4;
                        }
                        if distance(p, self.bass) == 0 {
                            cost += 6
                        }
                    }
                    cost += (hi - lo - 11).abs() + 2 * (hi - 64).abs();
                    if decision.offer(notes, cost) {
                        out = notes;
                    }
                }
            }
        }
        debug_assert!(decision.count > 0., "no voicing for {self:?}");
        (out, decision)
    }
}

// Every four-bar branch has a function. All sleep harmonies contain the
// pedal and every eight-bar resolution is reachable without a key change.
pub fn sentence(
    scene: Scene,
    key: i32,
    home: usize,
    route: u8,
    path: [crate::direction::Decision; 2],
    settling: f32,
) -> [Chord; 8] {
    use crate::direction::Action::*;
    let n = route as usize;
    let (away, other, turn) = if home == 5 {
        (
            [0, 3, 1, 0, 3, 1][n],
            [3, 0, 3, 1, 1, 0][n],
            [4, 2, 4, 3, 4, 2][n],
        )
    } else {
        (
            [3, 5, 3, 1, 5, 1][n],
            [5, 3, 1, 5, 1, 3][n],
            [4, 3, 4, 4, 3, 4][n],
        )
    };
    let mut degrees = [home; 8];
    for (half, choice) in path.iter().enumerate() {
        let start = half * 4;
        let phrase = if scene == Scene::Sleep {
            let slow = settling > 0.5;
            match choice.action {
                Space => [home, home, home, home],
                Answer => [other, other, away, away],
                Return => [home, home, home, home],
                _ if half == 0 && slow => [home; 4],
                _ => [home, home, away, away],
            }
        } else {
            match choice.action {
                State if n.is_multiple_of(2) => [home, home, away, away],
                State => [home, home, home, away],
                Answer => [away, away, other, turn],
                Lift => [other, away, turn, turn],
                Space => [home, home, other, other],
                Return => [home, home, away, turn],
            }
        };
        degrees[start..start + 4].copy_from_slice(&phrase);
    }
    degrees[0] = home;
    degrees[7] = home;
    std::array::from_fn(|i| {
        let degree = degrees[i];
        Chord::new(key, degree, (degree + n).is_multiple_of(2))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playable_voice_leading_across_all_roots() {
        let mut last = [51, 59, 67];
        for key in 33..=45 {
            {
                for degree in 0..6 {
                    for shade in [true, false] {
                        let chord = Chord::new(key, degree, shade);
                        for top in [60, 64, 69, 74, 79] {
                            let (voices, _) =
                                chord.voicing(last, top, chord.bass, &Default::default());
                            assert!(voices[0] >= 47 && voices[2] <= 73, "{voices:?}");
                            assert!(voices.windows(2).all(|w| w[1] >= w[0] + 3));
                            assert!(voices.iter().all(|v| chord.contains(*v)));
                            assert!(voices.iter().any(|v| distance(*v, chord.guide) == 0));
                            assert!(voices[0] - chord.bass >= 10);
                            last = voices;
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn release_space_preserves_an_octave_and_excludes_its_neighbours() {
    for bass in 26..=47 {
        let mut space = Spacing::default();
        space.bass(bass);
        for key in 32..=95 {
            assert_eq!(
                space.clear(key),
                key - bass >= 5 && distance(key, bass) != 1
            );
        }
    }
}
