//! Commit the two-bar voicings and the pitches of one act together.
//! Fewer than four solo attacks per bar. Store each choice only once,
//! leaving tempo, articulation and synthesis on the live transport.
use super::form::{Act, Form, Solo};
use crate::{
    ensemble::Presence,
    lane::Counterline,
    trace::{Rank, Voicing},
};

type Bar = Counterline<(Solo, Rank), 3>;

#[derive(Clone, Default)]
pub(super) struct Passage {
    pub melody: [Bar; 16],
    pub voicing: [Voicing; 8],
    pub last: i32,
}

impl Passage {
    /// The long chord opens into the widest gap between solo attacks.
    /// With early solo attacks the upper finger leads the answer.
    pub fn crest(&self, bar: u32, beat: f32) -> [f32; 3] {
        let i = bar as usize;
        let attacks =
            u32::from(self.melody[i].attacks) | u32::from(self.melody[i + 1].attacks) << 16;
        let mut start = 0;
        let mut gap = 0;
        let mut center = 0.;
        for end in 0..=32 {
            if end == 32 || attacks & (1 << end) != 0 {
                if end - start > gap {
                    gap = end - start;
                    center = (start + end) as f32 * 0.125;
                }
                start = end;
            }
        }
        let before_solo = center < 4.;
        let center = center.clamp(2.2, 4.85);
        let width = (gap as f32 * 0.05).clamp(0.56, 1.28);
        let offset = if before_solo { width } else { -width };
        [center - offset, center, center + offset].map(|t| t * beat)
    }

    pub fn upper(&self, bar: u32) -> [i32; 3] {
        let v = self.voicing[(bar / 2) as usize];
        [v.low, v.mid, v.high].map(|p| p as i32)
    }
}
impl Form {
    fn voice(&self, key: i32, bar: u32, act: Act, previous: &mut i32) -> Bar {
        let chord = self.harmony(key, bar, act);
        let mut choices = [Rank::default(); 16];
        let phrase = self.melody(bar, act, key);
        // The three defining notes are already voiced across their two
        // chords in Form::question. Only fit newly composed replies.
        if bar > 2
            && let Some(last) = phrase.iter().rposition(Option::is_some)
        {
            let next = self.harmony(key, bar + 1, act);
            let units = phrase[last].unwrap().value.units;
            let hold = if bar % 2 == 1 && units > (16 - last as u8) * 2 {
                next.mask & chord.mask
            } else {
                0
            };
            let landing = if act == Act::Distance && bar == 13 {
                // The next solo entry, after the written rests, is A'.
                self.head()
            } else {
                self.melody(bar + 1, act, key)
                    .into_iter()
                    .flatten()
                    .next()
                    .map_or(0, |n| {
                        (57..=78)
                            .filter(|&p| next.contains(p))
                            .min_by_key(|&p| (p - n.target).abs())
                            .unwrap()
                    })
            };
            choices = crate::line::plan(
                chord,
                57..=78,
                *previous,
                crate::line::Start::Voice,
                phrase.map(|n| n.map_or(0, |g| g.target as u8)),
                crate::line::Ending {
                    target: landing,
                    hold,
                },
            );
        }
        let mask = phrase
            .iter()
            .enumerate()
            .fold(0u16, |m, (i, n)| m | (u16::from(n.is_some()) << i));
        Counterline::write(mask, |s| {
            let step = s as usize;
            let note = phrase[step].unwrap();
            if bar <= 2 {
                choices[step] = crate::trace::Rank::search(
                    crate::decision::Rule::Theme,
                    57..=78,
                    note.target,
                    *previous,
                )
                .select(chord, Default::default(), |n| {
                    3 * (n - note.target).abs()
                        + if n == *previous && note.target != n {
                            8
                        } else {
                            0
                        }
                });
            }
            *previous = choices[step].note();
            Some((note, choices[step]))
        })
    }

    pub(super) fn passage(&self, key: i32, act: Act, mut upper: [i32; 3]) -> Passage {
        let mut last = 0;
        let melody: [Bar; 16] = std::array::from_fn(|b| self.voice(key, b as u32, act, &mut last));
        let mut carry = None;
        let voicing = std::array::from_fn(|pair| {
            let bar = pair * 2;
            let chord = self.harmony(key, bar as u32, act);
            let mut line = Presence::default();
            let mut pitches = 0u32;
            let mut include = |p: i32, beats: f32| {
                line.reserve(p, beats);
                pitches |= 1 << (p - 57);
            };
            if let Some((p, beats)) = carry.take() {
                include(p, beats);
            }
            for (half, part) in melody[bar..bar + 2].iter().enumerate() {
                let mut mask = part.attacks;
                while mask != 0 {
                    let s = mask.trailing_zeros() as u8;
                    mask &= mask - 1;
                    let (solo, choice) = part.at(s).unwrap();
                    let pitch = choice.note();
                    let units = solo.value.units;
                    let body = f32::from(units) * solo.gate / 8.;
                    let left = if mask == 0 {
                        (8 - half * 4) as f32 - s as f32 / 4.
                    } else {
                        (mask.trailing_zeros() as u8 - s) as f32 / 4.
                    };
                    include(pitch, body.min(left));
                    if half == 1
                        && mask == 0
                        && body > left
                        && pair < 7
                        && self.harmony(key, bar as u32 + 2, act).contains(pitch)
                    {
                        carry = Some((pitch, body - left));
                    }
                }
            }
            let (next, mut v) = chord.voicing(
                upper,
                73,
                crate::harmony::in_register(chord.bass, 27),
                &line,
            );
            upper = next;
            v.protected = pitches as f32;
            v
        });
        Passage {
            melody,
            voicing,
            last,
        }
    }
}

#[test]
fn chords_answer_the_position_of_the_solo_and_open_out_during_its_rest() {
    let mut passage = Passage::default();
    let rest = passage.crest(0, 1.);
    assert_eq!(rest[1], 4.);
    passage.melody[1].attacks = (1 << 2) | (1 << 6);
    let question = passage.crest(0, 1.);
    assert!(question[0] < question[1] && question[1] < question[2]);
    assert!(question[2] < 4.5);
    passage.melody.swap(0, 1);
    let answer = passage.crest(0, 1.);
    assert!(answer[0] > answer[1] && answer[1] > answer[2]);
    assert!(answer[2] > 1.5);
    assert!(question[1] < rest[1] && rest[1] < answer[1]);
    assert_eq!(passage.crest(0, 1.25), answer.map(|peak| peak * 1.25));
}
