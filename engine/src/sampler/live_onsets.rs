//! Test Pulse's sounding models through the real hands, pickup, filter and gate.
use super::{
    Model,
    onsets::{control, measure, play, step},
};
use crate::{
    circuit::Hands,
    development::Ground,
    instruments::{
        Strike,
        club::{Bass, ClubStep, Keyboard, Low, Patch},
    },
    rhythm::{Art, Value},
    timbre::Casting,
};

// Classify by the musical role, independently of the rack's decision and
// the measured rise. Both string polarizations share the same contact.
fn direct(model: Model, row: u8, layer: usize) -> bool {
    use Model::*;
    match model {
        Ensemble => row != 7,
        Swell | Horn | Unison => layer == 0,
        Recording | Membrane | Sub | Square | Stopped | Cavity | Resonant | Wire | Reed | Rotor
        | Pair | Pluck | Purl | Plectrum | Bridge | Fingerboard => true,
    }
}

fn check(score: ClubStep, row: u8, id: u16, covered: &mut [bool]) {
    let cutoff = control(row, score.sweep);
    let mut casting = Casting::default();
    casting.audition = Some((row as usize, id));
    casting.begin(5691, 1, 2);
    let events = play(&mut Hands::default(), score, casting.active);
    let mut first = [usize::MAX; 3];
    assert!(!events.is_empty());
    for (layer, (event, pickup, lane, primary)) in events.into_iter().enumerate() {
        // Pair is only excited by a recorded contact. Test the actual pair,
        // including its source, instead of running a free oscillator.
        let model = if event.env.blend > 0. {
            event.env.carrier
        } else {
            event.zone.model
        };
        assert_eq!(lane, row);
        assert_eq!(primary, direct(model, row, layer));
        covered[model as usize] |= primary;
        for (origin, rate) in first.iter_mut().zip([44100., 48000., 96000.]) {
            let (edge, body) = measure(event, pickup, rate, cutoff);
            // A low fundamental can reach the RMS threshold first.
            let ms = edge.min(body);
            if primary {
                assert!(
                    ms <= 12,
                    "model {} lane {row} voice {id} pitch {} ratio {} attack {} rate {rate}: edge {edge} ms, RMS {body} ms",
                    model as u8,
                    event.pitch,
                    event.ratio,
                    event.env.attack
                );
                *origin = (*origin).min(ms);
            } else {
                assert!(ms > *origin, "a sustained layer must follow the contact");
            }
        }
    }
}

#[test]
fn generated_contacts() {
    // The pedal string goes below the keyboard. Its delayed second
    // polarization is most exposed at the low end of the register.
    verify([
        (31, 48, 41, 27),
        (35, 53, 46, 28),
        (36, 60, 48, 30),
        (43, 72, 60, 33),
    ]);
}

#[test]
#[ignore = "full chromatic sweep of Pulse attacks at three sample rates"]
fn generated_contacts_chromatic() {
    // The drum and bass have smaller ranges than the upper voices.
    verify((0..34).map(|i| (26 + i % 25, 43 + i, 41 + i, 27 + i % 7)));
}

fn verify(registers: impl IntoIterator<Item = (i32, i32, i32, i32)>) {
    use Ground::*;
    use Patch::*;
    for (low, key, string, drum) in registers {
        for velocity in [0.5, 0.95] {
            let mut covered = [false; Model::Cavity as usize + 1];
            let note = |pitch, units| Strike {
                mark: Value::new(units, Art::Plain),
                ..Strike::held(pitch, 0.075 * velocity, f32::from(units) * 0.06, velocity)
            };
            // Both extremes of the physical controls in each timbre family.
            for id in (0..6).flat_map(|f| [1 + 64 * f, 64 + 64 * f]) {
                let mut run = |s, row| check(s, row, id, &mut covered);
                let mut kick = step(Pedal);
                kick.kit.as_mut().unwrap().tuning = drum;
                kick.beats.kick = Some(0.14 * velocity);
                run(kick, 0);
                for (ground, sound, units) in [
                    (Cell, Low::Sub, 4),
                    (Cell, Low::Square, 4),
                    (Cell, Low::Muted, 4),
                    (Cell, Low::Hollow, 4),
                    (Pedal, Low::Sub, 4),
                    (Pedal, Low::Sub, 64),
                    (Figure, Low::Sub, 64),
                    (Figure, Low::Square, 64),
                ] {
                    let mut s = step(ground);
                    s.bass = Some(Bass {
                        note: note(low, units),
                        sound,
                        rule: 0,
                    });
                    run(s, 4);
                }
                let mut play_key = |ground, row, patch, tone, pitch, units| {
                    let mut s = step(ground);
                    s.kit.as_mut().unwrap().tone = tone;
                    let hand = Some(Keyboard::single(patch, note(pitch, units)));
                    if row == 5 {
                        s.keys = hand;
                    } else {
                        s.figure = hand;
                    }
                    run(s, row);
                };
                for patch in [Acid, Cloud, Clavi, Round] {
                    play_key(Cell, 5, patch, 1, key, if patch == Cloud { 20 } else { 4 });
                }
                for patch in [Acid, Cloud] {
                    play_key(Cell, 6, patch, 1, key, 4);
                }
                for patch in [Pearl, FeltPulse] {
                    play_key(Figure, 6, patch, 1, key, 4);
                    play_key(Pedal, 5, patch, 1, string, 4);
                }
                play_key(Pedal, 5, Pearl, 2, string, 4);
                for patch in [Breath, Brass, RoundHorn, Choir] {
                    play_key(Figure, 5, patch, 1, key, 20);
                    play_key(Pedal, 6, patch, 1, key, 20);
                }
                let mut bow = step(Pedal);
                bow.bow[0] = Some(note(key, 20));
                run(bow, 7);
            }
            assert!(covered[1..].iter().all(|&yes| yes), "{covered:?}");
        }
    }
}

#[test]
fn brass_leaves_room_for_the_figure_throughout_the_phrase() {
    let levels = |ground, patch, pitch, reply| {
        let mut s = step(ground);
        let note = Strike::held(pitch, 0.075, 0.5, 0.8);
        let hand = Some(Keyboard::single(patch, note));
        if reply {
            s.figure = hand;
        } else {
            s.keys = hand;
        }
        let mut cast = Casting::default();
        cast.begin(5691, 1, 2);
        let events = play(&mut Hands::default(), s, cast.active);
        assert_eq!(events.len(), 2);
        [events[0].0.level, events[1].0.level]
    };
    for pitch in [43, 50, 52, 60] {
        // Keep the balance between the direct attack and its delayed bloom.
        let lead = levels(Ground::Figure, Patch::Brass, pitch, false);
        let horn = levels(Ground::Figure, Patch::RoundHorn, pitch, false);
        for (voice, reference) in lead.into_iter().zip(horn) {
            assert!((0.55..0.60).contains(&(voice / reference)));
        }
        assert_eq!(
            levels(Ground::Pedal, Patch::Brass, pitch, true),
            levels(Ground::Pedal, Patch::RoundHorn, pitch, true)
        );
    }
}
