//! One bounded score, written before the first attack of each record.
//! It stores musical intentions, never audio, live controls or "played" notes.
//! A cue replaces the unplayed suffix. Both decks read the same bridge.

use super::{Form, Method, Mix, Pulse, Random, Style, Track, house::Feel, program::Transition};
use crate::{
    direction::{Action, Decision, Place, Tree},
    movement::{Moment, Role},
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Line {
    #[default]
    Statement = 1,
    Reply,
    Hold,
    Rhythm,
    Passage,
}

#[derive(Default, Clone, Copy)]
struct Phrase {
    decision: Decision,
    after: Tree,
    bars: [Line; 4],
    parts: [super::development::Bar; 4],
    octaves: u8,
}

#[derive(Clone)]
pub(super) struct Arrangement {
    phrases: [Phrase; 60],
    bridge: [Phrase; 16],
    // Decisions beyond the playing phrase cannot affect a manual cue.
    heard: Tree,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            phrases: [Phrase::default(); 60],
            bridge: Default::default(),
            heard: Default::default(),
        }
    }
}
impl Arrangement {
    // Capture the head once, before the handover can mute either
    // deck. For a long piece use its own written hands and subject,
    // not the short-track cell used to cross the bridge.
    pub(super) fn material(&self, mut tr: Track, first: u32) -> crate::material::Material {
        use crate::material::Material;
        let index = first as usize / 4;
        // A four-bar segue can end halfway through a harmonic cycle.
        // Start at its first free pair, skipping any unwritten bars.
        let harmony = std::array::from_fn(|i| {
            tr.age = first + 2 * i as u32;
            let pair = tr.age as usize / 8 * 2;
            tr.path = [self.phrases[pair].decision, self.phrases[pair + 1].decision];
            tr.harmonic()
        });
        let support = harmony.map(Material::support);
        if !tr.development.extended() {
            return Material::new(tr.subject.head(), support, tr.cell_masks);
        }
        let mut bars = self.phrases[index..]
            .iter()
            .flat_map(|phrase| phrase.parts)
            .filter(|bar| bar.parts() != [0, 0]);
        if tr.development.ground == crate::development::Ground::Pedal {
            let mut opening = crate::material::Opening::default();
            let root = harmony[0].bass;
            // The first sounding pair can follow an instrumental intro.
            // Its two intervals, not the tune that joins later, define it.
            for bar in bars.take(4) {
                if let super::development::Bar::Pedal(plan) = bar {
                    let mask = plan.parts[0] | plan.parts[1];
                    opening.measure(
                        (0..16)
                            .filter(|s| mask & (1 << s) != 0)
                            .map(|s| (s, root + plan.interval(s))),
                    );
                }
            }
            return opening.finish(support);
        }
        let hands = std::array::from_fn(|_| {
            bars.next().map_or(0, |bar| {
                let [lead, reply] = bar.parts();
                lead | reply
            })
        });
        Material::new(tr.development.notes(), support, hands)
    }

    fn bridge(&mut self, outgoing: Track, blend: Transition, length: u32, mix: Mix) -> Tree {
        let mut current = None;
        let mut tree = self.heard;
        let cut = blend.harmony(length);
        let mut decision = Decision::default();
        for i in 0..length {
            let clock = outgoing.age + i;
            let place = match i as i32 - cut as i32 {
                ..=-3 => Place::Carry,
                -2..=1 => Place::Transition,
                _ => Place::Reprise,
            };
            if current != Some(place) || place == Place::Carry && clock.is_multiple_of(4) {
                let mut rng = Random::at(outgoing.phase.to_bits(), clock, 0x72dc);
                decision = tree.choose(place, mix, &mut rng);
                current = Some(place);
            }
            // A bass change deserves one clear downbeat. A delay can
            // finish the outgoing phrase before the next chord enters.
            let floor = i == blend.swap(length)
                || (blend == Transition::Percussion && i.abs_diff(cut) <= 1)
                || (blend == Transition::Echo && i + 1 == cut)
                || (length >= 8 && i % 4 == 3 && i != cut);
            let line = if floor { Line::Rhythm } else { Line::Passage };
            self.bridge[i as usize] = Phrase {
                decision,
                after: tree,
                bars: [line; 4],
                parts: Default::default(),
                octaves: 0,
            };
        }
        tree
    }

    // Index phrases in the record's own metre, including the bars sounded
    // under the preceding record. The first free phrase can start at bar 5.
    fn write(&mut self, track: Track, first: u32, end: u32, mix: Mix, mut tree: Tree) {
        // A shorter manual edit can cut an eight-bar pair in half.
        // Its unused half must not leak from an earlier record.
        self.phrases.fill(Phrase::default());
        for pair in first / 8..end.div_ceil(8) {
            let clock = first.max(8 * pair);
            let places = track.destinations(clock);
            let mut rng = Random::at(track.phase.to_bits(), clock, 0x1914);
            for (half, place) in places.into_iter().enumerate() {
                let index = 2 * pair as usize + half;
                let age = 4 * index as u32;
                if age + 4 <= first || age >= end {
                    continue;
                }
                let decision = tree.choose(place, mix, &mut rng);
                let moment = track.map.at(age.max(first));
                let bars = wording(&track, moment, decision.action);
                let parts = if track.development.extended() {
                    track.plan_parts(age, bars, decision)
                } else {
                    Default::default()
                };
                self.phrases[index] = Phrase {
                    decision,
                    after: tree,
                    bars,
                    parts,
                    octaves: octaves(&track, moment),
                };
            }
        }
    }
}

impl Pulse {
    // This is a look into the existing score. It never draws a second
    // decision or causes a future note to enter performance memory.
    pub(super) fn leaves_space(&self) -> bool {
        if self.next.is_some() || self.bar >= self.cue_at {
            return false;
        }
        let next = self.current.age as usize + 1;
        self.arrangement.phrases[next / 4].bars[next % 4] == Line::Rhythm
    }

    pub(super) fn conduct(&mut self, m: Mix) {
        if let Some(next) = &mut self.next {
            let i = next.age;
            if i == 0 {
                let length = self.plan.blend;
                let after = self
                    .arrangement
                    .bridge(self.current, self.transition, length, m);
                self.arrangement
                    .write(*next, length, next.span(self.plan), m, after);
            }
            let choice = self.arrangement.bridge[i as usize];
            self.arrangement.heard = choice.after;
            for deck in [&mut self.current, next] {
                deck.path = [choice.decision; 2];
                deck.phrase = choice.bars;
                deck.octave = false;
            }
        } else {
            if self.bar == 0 {
                self.arrangement
                    .write(self.current, 0, self.cue_at, m, self.arrangement.heard);
            }
            let age = self.current.age as usize;
            let chart = &self.arrangement.phrases;
            let current = chart[age / 4];
            self.arrangement.heard = current.after;
            self.current.path = [chart[age / 8 * 2].decision, chart[age / 8 * 2 + 1].decision];
            self.current.phrase = current.bars;
            self.current.parts = current.parts;
            self.current.octave = current.octaves & (1 << (age % 4)) != 0;
        }
    }
}

// Keep a house octave as a recognisable answer, never a second lead.
// The bass can use it on an existing pickup, at most once per marked bar.
fn octaves(track: &Track, m: Moment) -> u8 {
    if track.style != Style::House || matches!(m.role, Role::Close | Role::Space | Role::Suspend) {
        return 0;
    }
    let shape = match track.house_feel() {
        Feel::Octaves => 0b0101,
        Feel::Skip => 0b1001,
        Feel::Hold => 0,
        Feel::Tresillo => 0b0001,
    };
    if m.offset == 0 && matches!(m.role, Role::Theme | Role::Recall) {
        shape
    } else if (track.program.motif + m.index) % 2 == 1 {
        ((shape << 1) | (shape >> 3)) & 15
    } else {
        shape
    }
}

// A sentence has a distinct rhythm, including the silences. Changes of
// density are planned in phrases, not drawn separately by each performer.
fn wording(tr: &Track, m: Moment, action: Action) -> [Line; 4] {
    use Line::{Hold as H, Reply as A, Rhythm as R, Statement as S};
    use Method::*;
    use Role::*;
    use Style::*;
    if tr.development.extended() {
        return tr.sentence(m, action);
    }
    let method = tr.subject.method;
    let first = m.offset == 0;
    let edition = (tr.program.rhythm ^ tr.program.form ^ tr.program.motif) & 3;
    let alternate = (m.offset / 4 + edition) % 2 == 1;
    // The call and its bass answer keep the same length when the harmony
    // changes. The methods differ in *when* the second half can speak.
    let cell = match (tr.style, method) {
        (Minimal, Arch) => [S, A, R, R],
        (Minimal, Riff) => [S, H, A, R],
        (Minimal, Period) => [A, A, R, R],
        (Minimal, Pedal) => [H, R, R, R],
        (Dub, _) => [A, A, A, R],
        (Deep, Arch) => [H, A, H, R],
        (Deep, Period) => [S, H, R, H],
        (Deep, Pedal) => [H, H, R, R],
        (Deep, Riff) => [A, R, A, H],
        (House, _) => match tr.house_feel() {
            Feel::Octaves => [S, A, S, R],
            Feel::Skip => [A, H, R, A],
            Feel::Hold => [H, R, H, R],
            Feel::Tresillo => [A, R, A, H],
        },
    };
    match m.role {
        Theme if first => cell,
        Recall if first => [S, S, R, H],
        Space | Suspend if first => [S, R, H, R],
        Space | Suspend => {
            if alternate {
                [R, H, R, R]
            } else {
                [H, R, R, R]
            }
        }
        Close => {
            if first {
                [A, H, R, R]
            } else {
                [H, R, R, R]
            }
        }
        Response if first => [S, R, S, R],
        _ if action == Action::Space => [H, R, H, R],
        _ if tr.style == House && tr.house_feel() == Feel::Hold => {
            if alternate {
                [H, R, A, R]
            } else {
                [S, R, H, R]
            }
        }
        // One complete climb is more legible than three interrupted
        // phrases. Follow it with two bars of bass and percussion.
        Rise if first && method == Arch => [S, S, R, R],
        Crest if first => [S, H, S, R],
        _ if tr.style == House && tr.house_feel() == Feel::Octaves => [S, A, S, R],
        _ if tr.style == Dub => [A, A, A, R],
        _ if tr.mechanical() => [H, R, H, R],
        Rise | Crest => match (alternate, method) {
            (true, Arch | Period) => [H, A, S, R],
            (false, Arch | Period) => [S, R, S, H],
            (true, _) => [S, H, S, R],
            _ => [S, A, R, H],
        },
        Response if alternate => [S, H, R, R],
        Response => [H, A, S, R],
        _ if alternate => [H, A, R, R],
        _ => [A, R, H, R],
    }
}

impl Line {
    // Reserve the same space for both hands. Preserve the original indices
    // of omitted notes, the bass player's syncopation and the real gate.
    pub(super) fn phrase(self, tr: &mut Track, form: &mut Form) {
        use Line::*;
        let head = tr.keys.isolate_lowest_one();
        let last = |mask: u16| mask.checked_ilog2().map_or(0, |s| 1 << s);
        match self {
            Statement => {}
            Reply => {
                if form.response.is_none() {
                    let turn = if matches!(tr.moment.role, Role::Rise | Role::Crest)
                        && tr.style == Style::House
                        && matches!(tr.house_feel(), Feel::Octaves | Feel::Tresillo)
                    {
                        // Preserve a connecting step in the quicker
                        // house runs. The long-chord groove stays open.
                        (tr.keys ^ head).isolate_lowest_one()
                    } else {
                        0
                    };
                    tr.keys = head | turn | last(tr.keys);
                }
            }
            Hold | Passage => {
                tr.keys = head;
                form.response = None;
                if self == Hold {
                    form.sustain = form
                        .sustain
                        .max(if tr.style == Style::Dub { 8 } else { 12 });
                }
            }
            Rhythm => {
                tr.keys = 0;
                form.response = None;
                form.rest = true;
            }
        }
        // In a held house groove the whole chord plays the pickup.
        // Keep its spacing for the record. A rest (or a DJ handover)
        // never becomes an excuse to add another keyboard.
        if tr.style == Style::House
            && tr.house_feel() == Feel::Hold
            && tr.subject.method != Method::Pedal
            && tr.age.is_multiple_of(2)
            && tr.moment.role == Role::Theme
            && !tr.reduced()
            && self != Passage
            && head != 0
            && head <= 8
            && tr.keys == head
            && form.response.is_none()
        {
            let source = head.trailing_zeros() as u8;
            let at = [6, 10, 7, 11][tr.program.rhythm as usize % 4];
            form.response = Some(super::form::Answer {
                at,
                source,
                turn: None,
            });
        }
        form.low_only = form.attacks(tr) == 0 && (form.low_only || form.rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pulse::Playlist;

    #[test]
    fn committed_phrases_survive_live_edits_and_a_cue_discards_only_unheard_music() {
        let mix = Mix {
            pulse: 1.,
            bpm: 123.,
            energy: 0.6,
            light: 0.54,
            variety: 0.70,
            ..Default::default()
        };
        let other = Mix {
            energy: 0.08,
            light: 0.10,
            variety: 0.15,
            ..mix
        };
        for (bars, blend) in [(32, 16), (48, 4), (96, 8), (128, 16)] {
            let list = Playlist {
                bars,
                blend,
                count: 4,
                route: 228,
            };
            let mut band = Pulse::new(2149 * bars, 36, list);
            band.start_bar(mix, list);
            let draft = band.arrangement.phrases;
            let free = bars - blend;
            assert!(
                draft[..(free / 4) as usize]
                    .iter()
                    .all(|p| p.bars.contains(&Line::Rhythm))
            );
            for t in 1..free {
                band.start_bar(other, list);
                let expected = draft[(t / 4) as usize];
                assert_eq!(band.current.direction(), expected.decision);
                assert_eq!(band.current.line(), expected.bars[t as usize % 4]);
                if band.current.line() == Line::Rhythm {
                    assert_eq!(band.sequence.harmony | band.sequence.figure, 0);
                    assert_ne!(band.sequence.bass, 0);
                }
            }
            band.start_bar(mix, list);
            let next = band.arrangement.phrases;
            let shared = band.arrangement.bridge;
            for clock in 0..blend {
                if clock != 0 {
                    band.start_bar(other, list)
                }
                let stage = shared[clock as usize];
                assert_eq!(band.next.unwrap().direction(), stage.decision);
                assert_eq!(band.current.direction(), stage.decision);
                if clock == band.transition.swap(blend) {
                    assert_eq!(band.sequence.harmony | band.sequence.figure, 0);
                    assert_ne!(band.sequence.bass, 0);
                    assert_ne!(band.sequence.kick, 0);
                }
            }
            for i in 0..8 {
                band.start_bar(other, list);
                assert_eq!(
                    band.current.direction(),
                    next[((i + blend) / 4) as usize].decision
                );
            }
            let interrupted = band.current;
            let mut played = band.arrangement.heard;
            band.vary(826);
            band.start_bar(mix, list);
            assert_eq!(band.next.unwrap().age, 0);
            assert_eq!(band.current.age, interrupted.age + 1);
            let cut = band.transition.harmony(blend);
            let place = if cut >= 3 {
                Place::Carry
            } else {
                Place::Transition
            };
            let mut draw = Random::at(interrupted.phase.to_bits(), interrupted.age + 1, 0x72dc);
            assert_eq!(
                band.current.direction(),
                played.choose(place, mix, &mut draw)
            );
        }
    }

    #[test]
    fn bass_inherits_a_played_pitch_on_its_own_step_without_doubling_the_keys() {
        let mix = Mix {
            pulse: 1.,
            bpm: 126.,
            energy: 0.60,
            light: 0.54,
            variety: 0.70,
            ..Default::default()
        };
        let list = Playlist {
            bars: 48,
            blend: 16,
            count: 4,
            route: 228,
        };
        let mut answered = [false; 4];
        for seed in 1..=6 {
            let mut band = Pulse::new(23917 * seed, 36, list);
            for _ in 0..list.bars * 4 {
                band.start_bar(mix, list);
                if let Some((at, source, expected)) = band.refrain.foundation {
                    let previous = band.refrain.melody()[source as usize];
                    assert_ne!(previous, 0);
                    assert_eq!(i32::from(previous) % 12, expected % 12);
                    assert_ne!(band.sequence.bass & (1 << at), 0);
                    assert_ne!(band.sequence.bass.trailing_zeros(), u32::from(at));
                    assert_eq!(band.sequence.harmony | band.sequence.figure, 0);
                    let bass = band.step(at, mix).bass.unwrap();
                    assert_eq!(bass.rule, 15);
                    assert_eq!(bass.note.pitch, expected);
                    assert!((29..=47).contains(&expected) && band.chord.contains(expected));
                    answered[band.current.style as usize] = true;
                }
            }
        }
        assert_eq!(answered, [true; 4]);
    }
}
