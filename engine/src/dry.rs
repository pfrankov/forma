//! Source diagnostics. Bare voices, before echo, reverb, mix EQ and master.
//! To render raw stereo files set FORMA_DRY_DIR to an existing directory.
use super::*;
use crate::synth::{Bank, Colour, Frame, Note};
use std::{fs, path::PathBuf};

fn dry(n: Note, rate: usize, seconds: f32) -> Vec<Frame> {
    let wave = Wave::new(rate as f32);
    let mut bank = Bank::new(76322, &wave);
    bank.touch = [Touch {
        strike: 0.53,
        metal: 0.47,
        sustain: 0.5,
    }; PLAYERS];
    bank.play(n, &wave, Default::default());
    let mut data = Vec::new();
    for k in 0..(rate as f32 * seconds) as usize {
        if k % 128 == 0 {
            bank.prune();
        }
        let t = k as f32 / rate as f32;
        let stem = bank.tick(
            &wave,
            0.72 * (0.69 * t).sin() + 0.28 * (0.324 * t).sin(),
            1.,
            1.,
        );
        let (wire, bar, keys, bass) = bank.acoustic.tick();
        let mut sample = [0.; 2];
        for j in 0..2 {
            sample[j] =
                bass[j] + wire[j] + bar[j] + keys[j] + stem.iter().map(|s| s[j]).sum::<f32>();
        }
        data.push(sample);
    }
    data
}

fn played(colour: Colour, midi: i32, rise: f32, fall: f32) -> Note {
    Note {
        gate: None,
        colour,
        velocity: 0.58,
        midi,
        gain: 0.14,
        pan: 0.,
        rise,
        fall,
        tone: 0.54,
        delay: 0.,
    }
}

#[test]
fn the_key_lifts_after_the_onset_and_leaves_a_soft_tail() {
    use crate::rhythm::{Art, Value};
    use Colour::*;
    for rate in [44100, 48000, 96000] {
        for instrument in [
            Piano, Grand, String, Tine, Wood, Harp, Pipe, Air, Felt, Bass,
        ] {
            let take = |units| {
                let mut n = played(instrument, 57, 0.01, 1.8);
                n.delay = 0.07;
                n.gate = Some(Value::new(units, Art::Line).play(0, 0.5, 0., 1.));
                dry(n, rate, 0.61)
            };
            let short = take(2);
            let long = take(8);
            let off = (rate as f32 * 0.07) as usize + (rate as f32 / 8.).round() as usize;
            let energy = |v: &[Frame]| v.iter().flatten().map(|x| x * x).sum::<f32>();
            let first = short
                .iter()
                .zip(&long)
                .position(|(s, l)| s != l)
                .unwrap_or_else(|| panic!("no note-off for {} @ {rate}", instrument as u8));
            let a = energy(&short[rate * 4 / 10..]);
            let b = energy(&long[rate * 4 / 10..]);
            assert!(
                (off - 2..=off + 4).contains(&first),
                "instrument {} @ {rate} changed at {first} vs {off}",
                instrument as u8
            );
            assert!(energy(&short[off..off + rate / 50]) > 0.);
            assert!(
                a < b * 0.5,
                "instrument {} @ {rate}, tail {a} vs {b}",
                instrument as u8
            );
        }
    }
}

#[test]
fn isolated_sources() {
    use Colour::*;
    let rate = 48000;
    for (name, color, midi, rise, fall, seconds) in [
        ("bow", Air, 57, 0.57, 3.8, 5.),
        ("felt", Felt, 57, 0.7, 5., 5.),
        ("piano", Piano, 57, 0.009, 1.42, 4.),
        ("string", String, 57, 0.006, 0.53, 3.),
        ("wood", Wood, 57, 0.005, 0.32, 2.),
        ("harp_body", Harp, 57, 0.078, 2.05, 5.),
        ("bass", Bass, 45, 0.026, 0.36, 2.),
        ("tine", Tine, 57, 0.004, 0.37, 2.),
    ] {
        let data = dry(played(color, midi, rise, fall), rate, seconds);
        assert!(data.iter().flatten().all(|x| x.is_finite() && x.abs() < 1.));
        assert!(data.iter().flatten().any(|x| x.abs() > 0.02));
        let body = &data[rate * 19 / 100..rate * 44 / 100];
        let share = fundamental_share(body, if midi == 45 { 110. } else { 220. }, rate);
        println!("{name}: {:.1}% around f0", 100. * share);
        if matches!(color, Wood) {
            // The resonator reinforces only the fundamental. For a real
            // wood bar, upper modes are in its attack, not in the tail.
            let attack = &data[..rate * 36 / 1000];
            let initial = fundamental_share(attack, 220., rate);
            let bending = fundamental_share(attack, 4. * 220., rate);
            let high = fundamental_share(attack, 10. * 220., rate);
            println!("mallet onset: {initial} {bending} {high}");
            assert!((0.97..0.99995).contains(&share), "tube: {share}");
            assert!(initial < share - 0.04 && bending > 0.01 && high > 0.004);
        } else {
            assert!((0.02..0.88).contains(&share), "{name}: {share}");
        }
        if let Some(dir) = std::env::var_os("FORMA_DRY_DIR") {
            let bytes: Vec<u8> = data
                .iter()
                .flatten()
                .flat_map(|s| s.to_le_bytes())
                .collect();
            fs::write(PathBuf::from(dir).join(format!("{name}.f32")), bytes).unwrap();
        }
    }
}

// Integrate the spectrum around the fundamental with a Hann window.
// Parseval supplies the denominator without a production FFT dependency.
fn fundamental_share(data: &[Frame], f0: f64, rate: usize) -> f64 {
    let n = data.len() as f64;
    let mut total = 0.;
    let mut band = 0.;
    for channel in 0..2 {
        let window: Vec<f64> = data
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let a = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (n - 1.)).cos();
                a * x[channel] as f64
            })
            .collect();
        total += window.iter().map(|x| x * x).sum::<f64>() * n;
        let bin = f0 * n / rate as f64;
        for k in (bin * 0.85).ceil() as usize..=(bin * 1.15) as usize {
            let (s, c) = (std::f64::consts::TAU * k as f64 / n).sin_cos();
            let (mut x, mut y) = (1., 0.);
            let (mut a, mut b) = (0., 0.);
            for v in &window {
                a += v * x;
                b += v * y;
                (x, y) = (x * c - y * s, x * s + y * c);
            }
            band += 2. * (a * a + b * b);
        }
    }
    band / total
}
// Optional, deterministic microphone tests: several attacks at the same
// pitch followed by a connected turn. No room, level processing or samples.
#[test]
fn articulations() {
    use Colour::*;
    let w = Wave::new(48000.);
    let destination = std::env::var_os("FORMA_DRY_DIR").map(PathBuf::from);
    for (name, colour, transpose, rise, fall) in [
        ("pipe", Pipe, 0, 0.11, 1.31),
        ("nylon", String, 0, 0.009, 0.57),
        ("grand", Grand, 0, 0.012, 1.11),
        ("felt_keys", Piano, 0, 0.012, 1.11),
        ("electric", Tine, 0, 0.009, 0.79),
        ("low", Bass, -24, 0.024, 0.46),
        ("mallet", Wood, 0, 0.006, 0.31),
        ("harp", Harp, 0, 0.05, 0.91),
        ("air", Air, 0, 0.23, 0.78),
        ("soft", Felt, -12, 0.35, 0.95),
    ] {
        let mut bank = Bank::new(96784, &w);
        bank.touch = [Touch {
            strike: 0.54,
            metal: 0.44,
            sustain: 0.54,
        }; PLAYERS];
        let mut data = Vec::new();
        let mut peaks = [0.0f32; 3];
        let mut differences = [0.0f32; 3];
        let mut previous = 0.;
        for (i, (midi, velocity, length)) in [
            (60, 0.27, 1.2),
            (60, 0.58, 1.2),
            (60, 0.93, 1.2),
            (57, 0.74, 0.51),
            (60, 0.58, 0.28),
            (64, 0.69, 0.51),
            (67, 0.53, 0.39),
            (64, 0.39, 0.34),
            (62, 0.62, 0.5),
            (60, 0.45, 1.94),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 3 && destination.is_none() {
                break;
            }
            bank.play(
                Note {
                    gate: None,
                    midi: midi + transpose,
                    colour,
                    velocity,
                    gain: 0.083 + 0.05 * velocity,
                    tone: 0.57,
                    pan: 0.,
                    rise,
                    fall,
                    delay: 0.,
                },
                &w,
                Default::default(),
            );
            for s in 0..(w.rate * length) as usize {
                if s % 128 == 0 {
                    bank.prune();
                }
                let stem = bank.tick(&w, 0.14, 1., 1.);
                let (wire, board, keys, bass) = bank.acoustic.tick();
                let sample: Frame = std::array::from_fn(|j| {
                    bass[j]
                        + wire[j]
                        + board[j]
                        + keys[j]
                        + stem.iter().map(|part| part[j]).sum::<f32>()
                });
                if i < 3 && s < 9000 {
                    let energy = sample[0] * sample[0];
                    peaks[i] += energy;
                    differences[i] += (sample[0] - previous).powi(2);
                }
                previous = sample[0];
                assert!(sample[0].is_finite() && sample[1].is_finite());
                if destination.is_some() {
                    for v in sample {
                        data.extend(v.to_le_bytes());
                    }
                }
            }
        }
        let brightness: [f32; 3] = std::array::from_fn(|k| (differences[k] / peaks[k]).sqrt());
        println!("{name}: attack tilt {brightness:.4?}");
        assert!(brightness.iter().all(|b| b.is_finite() && *b > 0.));
        if let Some(dir) = &destination {
            fs::write(dir.join(format!("{name}.f32")), data).unwrap();
        }
    }
}

#[test]
fn inspect_registers() {
    use Colour::*;
    let Some(dir) = std::env::var_os("FORMA_SCALE_DIR").map(PathBuf::from) else {
        return;
    };
    let rate = 48000;
    for (name, colour, low, high, attack, life) in [
        ("nylon", String, 56, 78, 0.011, 0.62),
        ("grand", Grand, 47, 78, 0.012, 1.3),
        ("piano", Piano, 47, 78, 0.012, 1.3),
        ("electric", Tine, 47, 74, 0.010, 0.71),
        ("harp", Harp, 56, 74, 0.021, 1.21),
        ("marimba", Wood, 58, 76, 0.006, 0.42),
        ("bass", Bass, 30, 46, 0.027, 0.55),
        ("bow", Air, 50, 75, 0.32, 1.33),
        ("felt", Felt, 35, 69, 0.46, 2.2),
    ] {
        let mut bytes = Vec::new();
        let w = Wave::new(rate as f32);
        for velocity in [0.27, 0.73] {
            for midi in low..=high {
                let mut b = Bank::new(18343 + midi as u32, &w);
                b.touch = [Touch {
                    strike: 0.46,
                    metal: 0.51,
                    sustain: 0.59,
                }; PLAYERS];
                b.play(
                    Note {
                        gate: None,
                        colour,
                        midi,
                        velocity,
                        delay: 0.,
                        gain: 0.1,
                        pan: 0.,
                        rise: attack,
                        fall: life,
                        tone: 0.56,
                    },
                    &w,
                    Default::default(),
                );
                for s in 0..rate {
                    if s % 128 == 0 {
                        b.prune();
                    }
                    let track = b.tick(&w, 0.13, 1., 1.);
                    let (str, bar, keys, bass) = b.acoustic.tick();
                    for j in 0..2 {
                        let v = str[j]
                            + bar[j]
                            + keys[j]
                            + bass[j]
                            + track.iter().map(|p| p[j]).sum::<f32>();
                        bytes.extend(v.to_le_bytes());
                    }
                }
            }
        }
        fs::write(dir.join(format!("{name}_{low}_{high}.raw")), bytes).unwrap();
    }
}

// Same pitch, force, microphone gain and score. Leave enough time for a
// short note to die. Compare the *shapes* of the attacks after normalising
// their levels, not the absolute samples (which can differ by phase alone).
#[test]
fn repeated_attacks_change_more_than_their_volume() {
    use Colour::*;
    const SEGMENTS: usize = 18;
    let w = Wave::new(48000.);
    for (name, colour) in [
        ("nylon", String),
        ("grand", Grand),
        ("upright", Piano),
        ("electric", Tine),
        ("harp", Harp),
        ("bar", Wood),
        ("bass", Bass),
        ("viola", Air),
        ("cello", Felt),
        ("wind", Pipe),
    ] {
        let mut b = Bank::new(1739, &w);
        b.touch = [Touch {
            strike: 0.55,
            metal: 0.47,
            sustain: 0.44,
        }; PLAYERS];
        let mut curves = [[0_f64; SEGMENTS]; 3];
        for shape in &mut curves {
            let bow = matches!(colour, Air | Felt | Pipe);
            b.play(
                Note {
                    gate: None,
                    colour,
                    midi: if matches!(colour, Bass) { 38 } else { 62 },
                    gain: 0.09,
                    velocity: 0.62,
                    tone: 0.53,
                    delay: 0.,
                    pan: 0.,
                    rise: if bow { 0.068 } else { 0.011 },
                    fall: 0.11,
                },
                &w,
                Default::default(),
            );
            for i in 0..60000 {
                if i % 128 == 0 {
                    b.prune();
                }
                let layers = b.tick(&w, 0.18, 1., 1.);
                let (wire, bar, keys, bass) = b.acoustic.tick();
                if i < SEGMENTS * 480 {
                    let x = wire[0]
                        + bar[0]
                        + keys[0]
                        + bass[0]
                        + layers.iter().map(|t| t[0]).sum::<f32>();
                    shape[i / 480] += (x as f64).powi(2);
                }
            }
            let power = shape.iter().sum::<f64>();
            assert!(power > 1e-4 && power.is_finite(), "{name} has no attack");
            for window in shape {
                *window /= power;
            }
        }
        let difference = curves
            .windows(2)
            .map(|pair| {
                pair[0]
                    .iter()
                    .zip(pair[1])
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f64>()
            })
            .fold(0., f64::max);
        assert!(
            difference > 0.001,
            "repeated envelopes: {name} {difference}"
        );
    }
}
