//! An already sounded chord voice survives the change of root.
//! All three stages are decided on the preceding two-bar chord. Never
//! replace an opening theme note to make space for an ornament.
use super::{Act, Neon};
use crate::{
    harmony::distance,
    instruments::{Change, Voicing},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Suspension {
    pub lane: usize,
    pub from: i32,
    pub to: i32,
    pub at: u8,
}

impl Neon {
    // A suspension keeps the displaced note in the departing bank. Other
    // common tones can move between hands, including across an inversion.
    pub(super) fn link(&mut self, bar: u32, act: Act, beat: f32, chord: &mut Voicing) {
        let played = chord.sounding().map(|n| n.pitch);
        for (i, n) in played.into_iter().enumerate() {
            if chord.attacks(i)
                && let Some(j) = self.sounding.iter().position(|&p| p == n)
            {
                chord.ties[i] = (j + 1) as u8;
            }
        }
        self.sounding = played;
        // Only lengthen tones which the already written next chord keeps.
        // A new section does not yet have a harmonic decision.
        if bar < 14 {
            let next = bar + 2;
            let mut pitches = self.passage.upper(next);
            if act == Act::Distance && next < 12 {
                pitches[2] += 12;
            }
            for (lane, n) in chord.upper.iter_mut().enumerate() {
                if pitches.contains(&n.pitch) && n.pitch == played[lane] {
                    n.seconds = n.seconds.max(8. * beat);
                }
            }
        }
    }
    pub(super) fn prepare_suspension(&self, key: i32, bar: u32, act: Act) -> Option<Suspension> {
        // The reprise and the octave lift are written out in full.
        // Keep their boundaries clean. Leave a full chord between gestures.
        if bar >= 14 || (act == Act::Distance && bar == 10) {
            return None;
        }
        let next = bar + 2;
        let c = self.form.harmony(key, next, act);
        let current = self.chord;
        if c.mask == current.mask {
            return None;
        }
        let destination = self.passage.upper(next);
        let solo = self.passage.melody[next as usize].attacks;
        let pattern = self
            .form
            .figure(next, act)
            .map_or(0, |w| self.figure.rhythm(w));
        let preferred = match act {
            Act::Distance => [6, 4, 2],
            _ if self.map.at(self.bars % 48 + 2).pressure > 0.62 => [2, 4, 6],
            _ => [4, 2, 6],
        };
        let at = preferred.into_iter().find(|&at| {
            let i = at as usize;
            if solo & ((2 << i) - 1) != 0 {
                return false;
            }
            // Do not double the landing with the figure. The prior
            // arpeggio may continue only on a compatible tone.
            pattern & (1u16 << (i - 1) | 1 << i) == 0
        })?;
        let distant = act == Act::Distance && next < 12;
        for lane in [2, 1, 0] {
            let octave = if lane == 2 && distant { 12 } else { 0 };
            let from = self.upper[lane] + octave;
            let to = destination[lane] + octave;
            if !(1..=2).contains(&(from - to))
                || c.contains(from)
                || !current.contains(from)
                || distance(from, c.bass) == 1
            {
                continue;
            }
            // Resolve by step without a clustered second in the chord.
            if destination.iter().enumerate().any(|(i, &other)| {
                i != lane && ((from - other).abs() <= 2 || distance(other, from) == 1)
            }) {
                continue;
            }
            if self.last_hold.is_some_and(|(was, p, q)| {
                (p, q) == (from, to) && self.bars.wrapping_add(2).wrapping_sub(was) < 8
            }) {
                continue;
            }
            return Some(Suspension { lane, from, to, at });
        }
        None
    }
    pub(super) fn set_handoff(&mut self, key: i32, bar: u32, act: Act, beat: f32, v: &mut Voicing) {
        if let Some(s) = self.prepared.take() {
            debug_assert_eq!(v.upper[s.lane].pitch, s.to);
            let delay = f32::from(s.at) * 0.25 * beat;
            v.upper[s.lane].seconds -= delay;
            v.crest[s.lane] -= delay;
            v.change = Change::Hold {
                lane: s.lane,
                from: s.from,
            };
            let mut settle = *v;
            settle.change = Change::Resolve(s.lane);
            self.last_hold = Some((self.bars, s.from, s.to));
            self.resolution = Some((s, settle));
        } else if let Some(s) = self.prepare_suspension(key, bar, act) {
            let note = &mut v.upper[s.lane];
            debug_assert_eq!(note.pitch, s.from);
            note.seconds = beat * (8. + f32::from(s.at) * 0.25);
            self.prepared = Some(s);
        }
    }
}

#[test]
fn the_old_voice_continues_and_only_its_resolution_is_restruck() {
    use crate::score::Mix;
    let mut count = 0;
    for seed in 0..192 {
        let key = 33 + seed % 12;
        let mut score = Neon::new((13 + seed * 1139) as u32, key);
        let mut previous: Option<Voicing> = None;
        let mut waiting = None;
        let mut last = None;
        for bar in 0..96 {
            let m = Mix {
                neon: 1.,
                energy: 0.45,
                bpm: [45., 50., 58.][seed as usize % 3],
                ..Default::default()
            };
            for step in 0..16u8 {
                let events = score.step(step, key, m);
                if let Some(chord) = events.harmony {
                    let count_notes = (0..3).filter(|i| chord.attacks(*i)).count();
                    let tied = chord.ties.iter().filter(|&&v| v != 0).count();
                    for (i, old) in chord.ties.iter().copied().enumerate() {
                        if old != 0 {
                            assert!(!chord.attacks(i));
                            assert_eq!(
                                chord.upper[i].pitch,
                                previous.unwrap().upper[(old - 1) as usize].pitch
                            );
                            assert!(!chord.ties[..i].contains(&old));
                        } else if chord.starts_chord()
                            && chord.attacks(i)
                            && let Some(p) = previous
                        {
                            assert!(!p.upper.iter().any(|a| a.pitch == chord.upper[i].pitch));
                        }
                    }
                    if chord.starts_chord() {
                        assert_eq!(step, 0);
                        assert_eq!(bar % 2, 0);
                    }
                    match chord.change {
                        Change::Chord => {
                            assert_eq!(count_notes + tied, 3);
                        }
                        Change::Hold { lane, from } => {
                            let prior = previous.unwrap();
                            let s = score.resolution.unwrap().0;
                            assert_eq!(count_notes + tied, 2);
                            assert!(prior.chord.contains(from));
                            assert!(!chord.chord.contains(from));
                            assert_eq!(prior.upper[lane].pitch, from);
                            assert!(
                                (prior.upper[lane].seconds
                                    - 60. / m.bpm * (8. + s.at as f32 * 0.25))
                                    .abs()
                                    < 1e-5
                            );
                            assert!(!chord.attacks(lane));
                            assert!(waiting.is_none());
                            let to = chord.upper[lane].pitch;
                            if let Some((was, p, q)) = last
                                && (p, q) == (from, to)
                            {
                                assert!(bar - was >= 8);
                            }
                            last = Some((bar, from, to));
                            waiting = Some((bar, s.at, lane, from, to));
                        }
                        Change::Resolve(index) => {
                            let (b, at, i, from, to) = waiting.take().unwrap();
                            assert_eq!((b, at, i), (bar, step, index));
                            assert_eq!(count_notes, 1);
                            assert!(chord.attacks(index) && chord.chord.contains(to));
                            assert_eq!(chord.upper[i].pitch, to);
                            assert!((1..=2).contains(&(from - to)));
                            assert!(events.melody.is_none() && events.figure.is_none());
                            count += 1;
                        }
                    }
                    if chord.starts_chord() {
                        previous = Some(chord);
                    }
                }
            }
            assert!(waiting.is_none());
        }
    }
    assert!(count > 400);
    eprintln!("{count} prepared suspensions resolved");
}
