//! Test the attack after interpolation, pickup, filtering and articulation.
use super::*;
use crate::{
    circuit::{Circuit, Hands, Rack},
    development::Ground,
    instruments::{
        Strike,
        club::{Bass, ClubStep, Detail, Hits, Keyboard, Kit, Low, Patch},
    },
    rhythm::{Art, Value},
    synth::Random,
    timbre::{Cast, Casting},
};

const RATE: f32 = 48_000.;
const SWEEP: f32 = 0.6;
const SPEEDS: [f32; 3] = [0.84, 1., 1.19];

pub(super) fn step(ground: Ground) -> ClubStep {
    ClubStep {
        light: 0.5,
        timing: Default::default(),
        kit: Some(Kit {
            ground,
            keys_ground: ground,
            figure_ground: ground,
            skin: None,
            kick: 0,
            tuning: 31,
            top: [(0, ground); 2],
            blend: 0.,
            depth: 0.5,
            tone: 1,
            companion: 1,
            soften: 0.,
            bass_damping: 0.,
        }),
        sweep: SWEEP,
        drum_seed: 5691,
        colour: Random::new(5691),
        beats: Default::default(),
        bass: None,
        keys: None,
        figure: None,
        bow: [None; 2],
        comping: [None; 4],
    }
}

// Circuit::process on an isolated first step, before any sweep change.
pub(super) fn control(row: u8, sweep: f32) -> f32 {
    match row {
        4 => 0.67 + 0.33 * sweep,
        5 | 7 => 0.26 + 0.74 * sweep,
        6 => 0.35 + 0.65 * sweep,
        _ => 1.,
    }
}

pub(super) fn play(
    hands: &mut Hands,
    score: ClubStep,
    cast: Cast,
) -> Vec<(Event, Pickup, u8, bool)> {
    let mut circuit = Circuit::default();
    circuit.events = Some(Vec::new());
    hands.step(
        score,
        &mut Rack {
            cast,
            live: Some((&mut circuit, RATE)),
            slot: &mut Default::default(),
        },
    );
    circuit.events.unwrap()
}

// Same 45% first edge as tests/beat.test.js, plus the stereo RMS of the
// note itself. The first tick is the grid origin, including event.delay.
pub(super) fn measure(event: Event, pickup: Pickup, rate: f32, control: f32) -> (usize, usize) {
    let mut voice = Voice::start(event, rate, pickup);
    let mut edge = [0.; 60];
    let mut body = [0.; 60];
    let frame = |ms: usize| (rate * ms as f32 / 1000.).round() as usize;
    for ms in 0..60 {
        let width = frame(ms + 1) - frame(ms);
        let mut prev = [0.; 2];
        for i in 0..width {
            let mut out = [0.; 2];
            if voice.end > 0 {
                voice.tick(&mut out, control);
            }
            for ch in 0..2 {
                if i > 0 {
                    edge[ms] += (out[ch] - prev[ch]).abs();
                }
                body[ms] += out[ch] * out[ch];
            }
            prev = out;
        }
        edge[ms] /= (width - 1) as f32;
        body[ms] = (body[ms] / (2 * width) as f32).sqrt();
    }
    let crossing = |bins: [f32; 60]| {
        let peak = bins.iter().copied().fold(0., f32::max);
        assert!(
            peak > 0. && bins.iter().all(|x| x.is_finite()),
            "silent or invalid attack at zone {}",
            event.zone.index
        );
        bins.iter().position(|x| *x >= 0.45 * peak).unwrap()
    };
    (crossing(edge), crossing(body))
}

// Trigger real registrations, both velocity layers, alternate plucks and
// every drum kit. Track coverage by the bank's IDs, independent of order.
fn recordings(cast: Cast) -> Vec<(Event, Pickup, u8)> {
    let mut voices = vec![None; NAMES.split(',').count()];
    let mut hands = Hands::default();
    let mut strike = |score| {
        for (event, pickup, row, direct) in play(&mut hands, score, cast) {
            if direct && event.zone.model == Model::Recording {
                voices[event.zone.index as usize].get_or_insert((event, pickup, row));
            }
        }
    };
    // An eighth at 120 BPM. Only change reading speed in the replay below.
    let gate = Value::new(4, Art::Plain).play(0, 60. / 120., 0., 1.);
    let note = |z: Zone| Strike {
        mark: gate.note,
        ..Strike::held(
            z.center.round() as i32,
            0.075,
            gate.seconds,
            if z.layer == 2 { 1.04 } else { 0.62 },
        )
    };
    for (set, sound) in [
        (REED, Low::Muted),
        (DRAWBAR, Low::Hollow),
        (FULL, Low::Reed),
        (SOFT, Low::Picked),
        (FINGER, Low::Picked),
        (UPRIGHT, Low::Upright),
    ] {
        for &z in set {
            // A repeated hard pluck selects the second recorded take.
            for _ in 0..=usize::from(z.layer == 2) {
                let mut s = step(Ground::Cell);
                s.bass = Some(Bass {
                    note: note(z),
                    rule: 0,
                    sound,
                });
                strike(s);
            }
        }
    }
    for (set, patch) in [
        (ORGAN, Patch::Drawbars),
        (CLAVI, Patch::Clavi),
        (FM, Patch::FmPiano),
        (WURLI, Patch::Wurlitzer),
        (BRASS, Patch::Stab),
        (ENSEMBLE, Patch::Strings),
        (GUITAR, Patch::Guitar),
        (FELT, Patch::Felt),
        (HARP, Patch::Harp),
        (GRAND, Patch::Grand),
        (MALLETS, Patch::Mallet),
        (CLEAN, Patch::Clean),
        (CLARION, Patch::Pulse),
        (TENOR, Patch::Tenor),
        (HARMON, Patch::Harmon),
    ] {
        for &z in set {
            let wind = matches!(patch, Patch::Tenor | Patch::Harmon);
            let mut s = step(if wind { Ground::Changes } else { Ground::Cell });
            let key = Some(Keyboard::single(patch, note(z)));
            if wind {
                s.figure = key
            } else {
                s.keys = key
            }
            strike(s);
        }
    }
    // Both takes of the closed and open hat, with a tap or shaker.
    for (id, ground) in (0..16)
        .map(|id| (id, Ground::Cell))
        .chain([(0, Ground::Changes)])
    {
        for i in 1..=8 {
            let mut s = step(ground);
            let kit = s.kit.as_mut().unwrap();
            kit.kick = id;
            kit.top = [(id, ground); 2];
            s.drum_seed = i;
            s.beats = Hits {
                kick: Some(0.09),
                hat: Some((0.042, i & 2 > 0)),
                aperture: 0.4,
                clap: Some((0.065, 0.5)),
                detail: Some(if i & 4 > 0 {
                    Detail::Pickup(0.04)
                } else {
                    Detail::Tap(0.04)
                }),
                palm: false,
            };
            strike(s);
        }
    }
    voices
        .into_iter()
        .zip(NAMES.split(','))
        .map(|(v, name)| v.unwrap_or_else(|| panic!("unplayed recording: {name}")))
        .collect()
}

// Keep the selected tape even where nearest() would choose a neighbour.
// Recompute pickup resonances at the shifted pitch. Only an explicitly
// auditioned row changes timbre, so only that row needs to be replayed.
fn survey(seed: u32, audition: Option<(usize, u16)>, rates: &[f32], counts: &mut [usize; 60]) {
    let mut casting = Casting::default();
    casting.audition = audition;
    casting.begin(seed, 1, 2);
    let cast = casting.active;
    for ((event, pickup, row), name) in recordings(cast).into_iter().zip(NAMES.split(',')) {
        if audition.is_some_and(|(lane, _)| lane != row as usize) {
            continue;
        }
        let cutoff = control(row, SWEEP);
        let voice = cast.voice(row);
        for speed in SPEEDS {
            let shifted = Event {
                ratio: event.ratio * speed,
                ..event
            };
            let pickup = if speed == 1. {
                pickup
            } else {
                Pickup::at(shifted, voice.physical())
            };
            for &rate in rates {
                let (edge, body) = measure(shifted, pickup, rate, cutoff);
                // A soft fundamental can precede the bright edge, while
                // on a struck bar the short edge precedes the resonance.
                let first = edge.min(body);
                counts[first] += 1;
                assert!(
                    first <= 12,
                    "{name}, cast {seed}, voice {}, speed {speed}, rate {rate}, edge {edge} ms, body {body} ms",
                    voice.id()
                );
            }
        }
    }
}

#[test]
fn actual_attacks() {
    let mut counts = [0; 60];
    for seed in [782357, 5691] {
        survey(seed, None, &[RATE], &mut counts);
    }
    // The wider sweep caught late grazing shaker, bass, felt piano
    // and muted trumpet contacts at these settings.
    for player in [(2, 193), (4, 256), (5, 129), (6, 321)] {
        survey(5691, Some(player), &[96000.], &mut counts);
    }
}

#[test]
#[ignore = "full PCM sweep over both ends of every timbre family"]
fn all_timbres_and_rates() {
    let rates = [44100., 48000., 96000.];
    let mut counts = [0; 60];
    for family in 0..6 {
        for id in [1 + 64 * family, 64 + 64 * family] {
            for row in 0..7 {
                survey(5691, Some((row, id)), &rates, &mut counts);
            }
        }
    }
    let played = counts.iter().sum::<usize>();
    assert_eq!(
        played,
        NAMES.split(',').count() * 12 * SPEEDS.len() * rates.len()
    );
    println!(
        "{played} onsets by millisecond (0–12): {:?}",
        &counts[..=12]
    );
}

#[test]
fn quiet_lead_ins_stay_outside_the_grid() {
    let mut delayed = 0;
    for ((event, _, _), name) in recordings(Cast::default())
        .into_iter()
        .zip(NAMES.split(','))
    {
        for ratio in SPEEDS {
            // Isolate the recording's cue from the performer's gestures.
            let mut hit = Event {
                zone: Zone {
                    pressure: 0.,
                    ..event.zone
                },
                ratio,
                level: 0.35,
                pan: 0.31,
                env: Envelope::drum(12000., 0.0005, 0.12, 0.055),
                ..Default::default()
            };
            let (edge, body) = measure(hit, Pickup::default(), RATE, 1.);
            assert!(
                edge.min(body) <= 12,
                "{name}, speed {ratio}, edge {edge} ms, body {body} ms"
            );
            if hit.zone.start > 0 {
                hit.zone.start = 0;
                let (a, b) = measure(hit, Pickup::default(), RATE, 1.);
                delayed += usize::from(a.min(b) > 12);
            }
        }
    }
    assert!(delayed > 0, "uncued quiet lead-ins must be detectable");
}
