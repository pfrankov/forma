use super::*;
use crate::{decision::Rule, mix::Program, trace::Slot};

fn step(score: &mut Score, mix: Mix) -> Slot {
    let mut slot = Slot::default();
    let mut out = Output {
        cast: score.casting.active,
        live: None,
        slot: &mut slot,
    };
    score.advance(mix, &mut out);
    slot
}

fn piece(seed: u32) -> Score {
    Score::new(
        seed,
        crate::pulse::Playlist {
            bars: 48,
            blend: 16,
            count: 4,
            route: 65764,
        },
    )
}

#[test]
fn a_request_cannot_recolour_the_performing_score_mid_bar() {
    let mut score = piece(782357);
    let club = Mix {
        pulse: 1.,
        bpm: 126.,
        ..Default::default()
    };
    let neon = Mix {
        neon: 1.,
        bpm: 50.,
        ..Default::default()
    };
    let quiet = Mix {
        still: 1.,
        bpm: 60.,
        ..Default::default()
    };
    step(&mut score, club);
    for _ in 1..16 {
        step(&mut score, neon);
        assert!(matches!(score.program(), Program::Pulse(_)));
    }
    step(&mut score, neon);
    for _ in 1..16 {
        step(&mut score, quiet);
        assert!(matches!(score.program(), Program::Neon(_)));
    }
    step(&mut score, quiet);
    assert!(matches!(score.program(), Program::Acoustic));
    assert_eq!(score.idea.unwrap().sung, [0; 2]);
}

#[test]
fn a_return_keeps_the_turn_and_the_rests_on_another_chord() {
    let mut score = piece(2754301980);
    let mix = Mix {
        still: 1.,
        bpm: 60.,
        variety: 0.48,
        energy: 0.38,
        ..Default::default()
    };
    let mut lines = [Vec::new(), Vec::new()];
    for _ in 0..25 * 16 {
        let s = step(&mut score, mix);
        if let Some(n) = s.notes.iter().find(|e| e.row == 5.) {
            assert_eq!(s.choices[0].pitch, n.note);
            if matches!(s.h.bar as u32, 5 | 25) {
                let side = usize::from(s.h.bar == 25.);
                lines[side].push((s.h.step as u8, n.note as u8));
                assert_eq!(s.h.edit, if side == 0 { 1. } else { 4. });
            }
        }
    }
    assert_eq!(lines[0], [(2, 67), (6, 71), (9, 69)]);
    assert_eq!(lines[1], [(2, 66), (6, 71), (9, 66)]);
}

#[test]
fn a_silent_bar_does_not_erase_the_last_played_pitch_or_invent_an_intro() {
    for sleep in [false, true] {
        let mut score = piece(782357);
        score.enabled = if sleep { 41 } else { 125 };
        let mix = Mix {
            still: f32::from(!sleep),
            sleep: f32::from(sleep),
            bpm: 60.,
            variety: if sleep { 0.32 } else { 0.48 },
            energy: if sleep { 0.21 } else { 0.38 },
            ..Default::default()
        };
        let mut last = 0.;
        let mut after_rest = false;
        let mut silent = 0;
        for _ in 0..64 * 16 {
            let s = step(&mut score, mix);
            if s.h.intro > 0. {
                assert_eq!(s.h.harmony, 0.);
                assert_eq!(s.h.home_bar, 0.);
            }
            if let Some(n) = s.notes.iter().find(|e| e.row == 5.) {
                let r = s.choices[0];
                if r.kind != Rule::Recall as u8 as f32 {
                    assert_eq!(r.previous, last, "bar {} step {}", s.h.bar, s.h.step);
                    after_rest |= silent > 16 && last != 0.;
                }
                last = n.note;
                silent = 0;
            } else {
                silent += 1;
            }
        }
        assert!(after_rest);
        score.vary(19881226);
        let s = step(&mut score, mix);
        assert_eq!(s.h.requested, 1.);
        assert_eq!(score.idea.unwrap().sung, [0; 2]);
    }
}

#[test]
fn a_minimal_response_reorders_real_notes_then_leaves_the_reprise_alone() {
    let mut score = piece(782357);
    let mix = Mix {
        pulse: 1.,
        bpm: 126.,
        energy: 0.60,
        light: 0.54,
        depth: 0.82,
        space: 0.56,
        variety: 0.70,
        ..Default::default()
    };
    let mut lines = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut waiting = None;
    for _ in 0..25 * 16 {
        let s = step(&mut score, mix);
        if let Some(n) = s
            .notes
            .iter()
            .filter(|e| e.row == 5.)
            .max_by_key(|e| e.note as i32)
        {
            let rank = s.choices.iter().find(|r| r.row == 5.).unwrap();
            let bar = s.h.bar as usize;
            if let Some(i) = [1, 9, 11, 25].iter().position(|&b| b == bar) {
                lines[i].push((s.h.step as u8, n.note as u8));
                if i == 1 || i == 2 {
                    let source = lines[0]
                        .iter()
                        .find(|x| x.0 as f32 + 1. == rank.borrowed)
                        .unwrap();
                    assert_eq!((rank.original, rank.pitch), (source.1 as f32, n.note));
                    if let Some(remaining) = waiting {
                        assert_eq!(remaining, rank.price);
                    }
                    waiting = if s.h.step == 13. {
                        None
                    } else {
                        Some(rank.remaining)
                    };
                }
            }
        }
    }
    assert_eq!(lines[0], [(1, 48), (9, 51), (13, 55)]);
    assert_eq!(lines[1], [(1, 55), (9, 51), (13, 48)]);
    assert_eq!(lines[2], [(1, 51), (9, 55), (13, 48)]);
    assert_eq!(lines[0], lines[3]);
}

#[test]
fn pulse_opening_has_a_single_statement_and_a_rhythm_section_answer() {
    let mut score = piece(782357);
    let mix = Mix {
        pulse: 1.,
        bpm: 126.,
        energy: 0.60,
        light: 0.54,
        space: 0.56,
        depth: 0.82,
        variety: 0.70,
        ..Default::default()
    };
    let mut calls = [0; 8];
    let mut floor = [true; 8];
    let mut pulse = [0; 8];
    for _ in 0..8 * 16 {
        let s = step(&mut score, mix);
        let bar = s.h.bar as usize - 1;
        // A grip counts as one melodic attack, however many fingers play it.
        calls[bar] += u32::from(s.notes.iter().any(|n| n.row == 5. && n.level > 0.));
        for n in s.notes.iter().filter(|n| n.level > 0.) {
            if n.row >= 5. {
                floor[bar] = false;
            }

            if n.row == 4. || n.row == 0. {
                pulse[bar] += 1;
            }
        }
    }
    assert_eq!(calls[0], 3);
    assert!((5..=10).contains(&calls.iter().sum::<u32>()), "{calls:?}");
    assert!(floor.windows(2).any(|p| p == [true, true]), "{floor:?}");
    assert!(pulse.into_iter().all(|n| n >= 3));
}

#[test]
fn the_incoming_house_bass_establishes_the_root_before_its_octave() {
    let mut score = piece(782357);
    let mix = Mix {
        pulse: 1.,
        bpm: 126.,
        energy: 0.60,
        light: 0.54,
        space: 0.56,
        depth: 0.82,
        variety: 0.70,
        ..Default::default()
    };
    let mut octaves = [0u32; 16];
    let mut root = [false; 16];
    for _ in 0..152 * 16 {
        let frame = step(&mut score, mix);
        if frame.h.bar < 137. {
            continue;
        }
        let bar = frame.h.bar as usize - 137;
        for note in frame.notes.iter().filter(|n| n.row == 4.) {
            assert_eq!(note.instrument, 35.);
            if note.note == frame.h.root {
                root[bar] = true;
            }
            if note.note == frame.h.root + 12. {
                octaves[bar] += 1;
            }
        }
    }
    assert!(root[..8].iter().all(|b| *b), "{root:?}");
    assert_eq!(octaves[..2], [0, 0], "{octaves:?}");
    assert!(octaves.iter().all(|&n| n <= 1), "{octaves:?}");
    assert!(
        (2..=5).contains(&octaves[8..].iter().sum::<u32>()),
        "{octaves:?}"
    );
}

#[test]
fn a_hook_can_be_recognised_in_the_bass_then_the_same_rhythm_returns_before_the_answer() {
    let mut score = piece(782357);
    let mix = Mix {
        pulse: 1.,
        bpm: 126.,
        energy: 0.60,
        light: 0.54,
        depth: 0.82,
        space: 0.56,
        variety: 0.70,
        ..Default::default()
    };
    let mut link = Vec::new();
    let mut upper: [Vec<(u8, u8)>; 8] = Default::default();
    for _ in 0..8 * 16 {
        let s = step(&mut score, mix);
        for n in s.notes.iter().filter(|n| n.level > 0.) {
            let bar = s.h.bar as usize - 1;
            if n.row == 5. && !s.notes.iter().any(|m| m.row == 5. && m.note > n.note) {
                upper[bar].push((s.h.step as u8, n.note as u8));
            }
            if n.row == 4. && bar == 2 {
                link.push(n.note as u8);
            }
            if bar == 2 || bar == 3 {
                assert!(n.row < 5.);
            }
        }
    }
    assert_eq!(link, upper[0].iter().map(|p| p.1 - 12).collect::<Vec<_>>());
    assert_eq!(upper[0], upper[4]);
    assert_eq!(upper[0].len(), 3);
}

#[test]
fn the_second_hand_marks_the_same_hook_in_a_compact_register() {
    for seed in [782357, 614971, 3194661, 89581, 1794197756, 1762096025] {
        let mut score = piece(seed);
        let mix = Mix {
            pulse: 1.,
            bpm: 126.,
            energy: 0.6,
            light: 0.54,
            space: 0.56,
            depth: 0.82,
            variety: 0.7,
            ..Default::default()
        };
        let mut previous = None;
        let mut replies = 0;
        for _ in 0..32 * 16 {
            let s = step(&mut score, mix);
            let mut dyad = s
                .notes
                .iter()
                .filter(|n| n.level > 0. && n.row == 6.)
                .map(|n| n.note as i32);
            if let Some(pitch) = dyad.next() {
                let top = dyad.next().unwrap_or(pitch);
                assert!(
                    top.abs_diff(pitch) <= 9,
                    "{seed} bar {} voicing {pitch} {top}",
                    s.h.bar
                );
                if let Some(old) = previous {
                    assert!(
                        top.abs_diff(old) <= 7,
                        "{seed} bar {} jump {old} {top}",
                        s.h.bar
                    );
                }
                previous = Some(top);
                replies += 1;
            }
        }
        assert!(replies > 0, "missing supporting voice {seed}");
    }
}

#[test]
fn shaker_and_hand_percussion_leave_the_played_hook_clear() {
    for seed in [782357, 614971, 3194661, 89581, 1794197756, 1762096025] {
        let mut score = piece(seed);
        let mix = Mix {
            pulse: 1.,
            bpm: 126.,
            energy: 0.6,
            light: 0.54,
            space: 0.56,
            depth: 0.82,
            variety: 0.7,
            ..Default::default()
        };
        let mut taps = 0;
        for _ in 0..48 * 16 {
            let s = step(&mut score, mix);
            if s.h.step == 0. {
                let hand = s.h.shaker as u16 | s.h.skins as u16;
                assert_eq!(
                    hand & (s.h.figure as u16 | s.h.harmony as u16),
                    0,
                    "{seed} bar {}",
                    s.h.bar
                );
                assert!(hand.count_ones() <= 4, "{seed} bar {} {hand:016b}", s.h.bar);
                taps += hand.count_ones();
            }
        }
        assert!(taps >= 16, "the drummer disappeared {seed}: {taps}");
    }
}

#[test]
fn short_openings_keep_their_identity_in_the_second_sentence() {
    for (seed, tempo) in [(3194661, 114.), (89581, 124.)] {
        let mut score = piece(seed);
        let mix = Mix {
            pulse: 1.,
            bpm: tempo,
            energy: 0.60,
            light: 0.54,
            depth: 0.82,
            space: 0.56,
            variety: 0.70,
            ..Default::default()
        };
        let mut line: [Vec<(u8, Vec<u8>)>; 6] = Default::default();
        for _ in 0..6 * 16 {
            let s = step(&mut score, mix);
            let mut keys: Vec<_> = s
                .notes
                .iter()
                .filter(|e| e.row == 5. && e.level > 0.)
                .map(|e| e.note as u8)
                .collect();
            if !keys.is_empty() {
                keys.sort();
                line[s.h.bar as usize - 1].push((s.h.step as u8, keys));
            }
        }
        if seed == 3194661 {
            // The three-note descent crosses the bar line. Preserve
            // that rhythm and direction against the new harmony.
            for pair in [0, 4] {
                let tones: Vec<_> = line[pair..pair + 2]
                    .iter()
                    .flatten()
                    .map(|(at, pitches)| (*at, *pitches.last().unwrap()))
                    .collect();
                assert_eq!(
                    tones.iter().map(|t| t.0).collect::<Vec<_>>(),
                    [10, 3, 12],
                    "{line:?}"
                );
                assert!(
                    tones
                        .windows(2)
                        .all(|p| (1..=5).contains(&(i32::from(p[0].1) - i32::from(p[1].1)))),
                    "{line:?}"
                );
            }
        } else {
            for bar in [0, 2, 4] {
                let group = &line[bar];
                assert_eq!(group.len(), 2, "{line:?}");
                assert_eq!(group[0].1, group[1].1);
                assert!(group[1].1.len() >= 2 && !group[1].0.is_multiple_of(4));
                assert_eq!(group[1].0, line[0][1].0);
                assert!(line[bar + 1].is_empty());
            }
        }
    }
}

#[test]
fn a_quiet_answer_uses_the_question_but_leaves_room_for_the_return() {
    let mut score = piece(3194661);
    score.enabled = 125;
    let mix = Mix {
        still: 1.,
        bpm: 60.,
        variety: 0.48,
        energy: 0.38,
        ..Default::default()
    };
    let mut bars = [const { Vec::new() }; 25];
    for bar in &mut bars {
        for at in 0..16 {
            let slot = step(&mut score, mix);
            if let Some(n) = slot.notes.iter().find(|n| n.row == 5.) {
                bar.push((at, n.note as u8));
            }
        }
    }
    assert_eq!(bars[0], [(2, 69), (6, 64)]);
    assert_eq!(bars[2], [(3, 69), (8, 64)]);
    assert_eq!(bars[8], [(2, 67), (6, 64)]);
    assert_eq!(bars[24], bars[0]);
}

#[test]
fn long_keys_resolve_with_the_strings_and_let_the_next_key_in() {
    let mix = Mix {
        sleep: 1.,
        bpm: 49.,
        variety: 0.32,
        energy: 0.21,
        ..Default::default()
    };
    for seed in [782357, 3194661] {
        let mut score = piece(seed);
        score.enabled = 41;
        let mut notes = Vec::new();
        for bar in 1..=15 {
            for at in 0..16 {
                let slot = step(&mut score, mix);
                let h = slot.h;
                if seed == 782357 && at == 0 {
                    let desks = [h.held_a, h.held_b, h.held_c];
                    match bar {
                        9 | 10 => assert_eq!(desks, [51., 55., 67.]),
                        11 => assert_eq!(desks, [51., 55., 65.]),
                        15 => assert_eq!(desks, [51., 58., 67.]),
                        _ => (),
                    }
                }
                if let Some(n) = slot.notes.iter().find(|n| n.row == 5.) {
                    notes.push((bar, at, n.note as u8, n.units as u8));
                }
            }
        }
        if seed == 782357 {
            assert_eq!(notes, [(9, 9, 58, 24), (13, 4, 58, 24), (15, 7, 63, 24)]);
        } else {
            assert!(notes.ends_with(&[(14, 13, 69, 16), (15, 5, 67, 24)]));
        }
    }
}

#[test]
fn live_quiet_desks_and_the_inner_hand_share_the_performed_phrase() {
    use crate::{harmony::distance, stage::flag};
    let mut supported = 0;
    let mut carries = 0;
    for sleeping in [true, false] {
        let m = Mix {
            still: f32::from(!sleeping),
            sleep: f32::from(sleeping),
            bpm: if sleeping { 49. } else { 60. },
            variety: 0.48,
            energy: 0.38,
            ..Default::default()
        };
        for seed in (1..=64).map(|v| v * 1492).chain([782357, 3194661]) {
            let mut score = piece(seed);
            let mut release = 0.;
            let mut written_end = 0;
            for bar in 0..32 {
                let mut sung = [None; 16];
                let mut replies = 0;
                for at in 0..16 {
                    let s = step(&mut score, m);
                    let h = s.h;
                    let voices = [h.held_a, h.held_b, h.held_c].map(|p| p as i32);
                    if at == 0 {
                        let chord = score.chord().unwrap();
                        let mut prev = 0;
                        for p in voices.into_iter().filter(|v| *v != 0) {
                            assert!(p >= prev + 3 && p <= 74 && chord.contains(p));
                            assert!(p >= h.pedal as i32 + 8);
                            if h.line_pitch == 0. {
                                assert_eq!(
                                    voices
                                        .iter()
                                        .filter(|&&q| q > 0 && distance(q, p) == 0)
                                        .count(),
                                    1
                                );
                            }
                            prev = p;
                        }
                        let v = s.inversion;
                        for (held, winner) in voices.into_iter().zip([v.low, v.mid, v.high]) {
                            if held > 0 {
                                assert_eq!(held, winner as i32);
                            }
                        }
                        carries += usize::from(h.line_prior == 1.);
                        if sleeping {
                            assert_eq!(h.figure, 0.);
                        }
                    }
                    assert_eq!(h.figure as u16 & h.harmony as u16, 0);
                    if let Some(n) = s.notes.iter().find(|n| n.row == 5.) {
                        let tick = 16 * bar + at;
                        assert!(written_end <= 2 * tick);
                        written_end = 2 * tick + n.units as usize;
                        let attack = tick as f32 * 15. / m.bpm + n.delay;
                        assert!(attack >= release, "{seed} bar {} step {at}", bar + 1);
                        release = attack + n.seconds;
                        sung[at] = Some(*n);
                    }
                    if let Some(n) = s.notes.iter().find(|n| n.row == 6.) {
                        replies += 1;
                        assert!(!sleeping && replies == 1 && n.note > 0.);
                        let src = h.reply_from as usize - 1;
                        assert!(src < at);
                        let v = sung[src].unwrap();
                        assert_eq!(h.reply_key, v.note);
                        assert_eq!(s.choices[1].pitch, n.note);
                        assert_eq!(h.reply_low, h.pedal);
                        assert!(!voices.contains(&(n.note as i32)));
                        for p in voices.into_iter().filter(|p| *p > 0) {
                            assert!(
                                p.abs_diff(n.note as i32)
                                    >= if p.min(n.note as i32) < 60 { 3 } else { 2 }
                            );
                        }
                        assert!((3.0..=9.).contains(&(v.note - n.note)));
                        assert!(
                            h.reply_next == 0. || distance(n.note as i32, h.reply_next as i32) > 0
                        );
                        let lag = (at - src) as f32 * 15. / m.bpm + n.delay - v.delay;
                        assert!(lag > 0. && lag + n.seconds <= v.seconds);
                        supported += 1;
                    }
                }
            }
        }
    }
    assert!(supported > 100 && carries > 100);
    let mut piano_only = piece(782357);
    piano_only.enabled = flag(Part::Keys);
    for _ in 0..16 * 8 {
        let s = step(
            &mut piano_only,
            Mix {
                still: 1.,
                bpm: 60.,
                ..Default::default()
            },
        );
        assert_eq!(
            [s.h.reply_low, s.h.reply_low_at, s.h.pedal, s.h.held_a],
            [0.; 4]
        );
        assert_eq!(s.inversion.count, 0.);
    }
}

#[test]
fn sustained_neon_notes_never_compete_with_the_figure_for_the_top_line() {
    let m = Mix {
        neon: 1.,
        bpm: 50.,
        ..Default::default()
    };
    let mut sustained = 0;
    let mut echoes = 0;
    let mut total = 0;
    let mut shared = 0;
    for seed in (1..=32).map(|s| s * 1492).chain([782357, 3194661]) {
        let mut score = piece(seed);
        let mut recent = [(0., 0.); 2];
        let mut solo = None;
        for t in 0..52 * 16 {
            let s = step(&mut score, m);
            let h = s.h;
            if let Some(note) = s.notes.iter().find(|n| n.row == 5.) {
                let pitches = [h.held_a, h.held_b, h.held_c];
                assert_ne!(
                    s.inversion.protected as u32 & (1 << (note.note as u8 - 57)),
                    0
                );
                total += 1;
                shared += u32::from(pitches.contains(&note.note));
                solo = Some((t, note.note, t as f32 * 0.3 + note.delay + note.seconds));
            }
            if let Some(n) = s.notes.iter().find(|n| n.row == 6.) {
                assert_eq!(s.choices[1].pitch, n.note);
                // A new 48-bar piece has a different player and a rest
                // of at least two full bars. Check repetitions per phrase.
                assert_ne!(
                    recent,
                    [(n.instrument, n.note); 2],
                    "seed {seed}, bar {}.{}",
                    h.bar,
                    h.step
                );
                recent = [recent[1], (n.instrument, n.note)];
                if let Some((start, pitch, until)) = solo {
                    if t as f32 * 0.3 + 0.0001 < until {
                        assert!(n.note <= pitch - 3.);
                        assert!(
                            (3..=5)
                                .contains(&crate::harmony::distance(pitch as i32, n.note as i32))
                        );
                        assert!(h.line_seconds > 0.);
                        sustained += 1;
                    } else if h.line_pitch > 0. {
                        echoes += 1;
                    }
                    if h.line_pitch > 0. {
                        assert_eq!(h.line_pitch, pitch);
                        assert_eq!(
                            ((h.bar - h.line_prior - 1.) * 16. + h.line_at - 1.) as i32,
                            start
                        );
                    }
                } else {
                    assert_eq!(h.line_pitch, 0.);
                }
            }
        }
    }
    assert_eq!(shared, 0, "doubled melody over {total} attacks");
    assert!(sustained > 100 && echoes > 100);
}

#[test]
fn the_clock_and_the_record_enter_together_after_a_quiet_score() {
    for seed in [15014, 10237, 5312, 782357] {
        let mut score = piece(seed);
        let quiet = Mix {
            still: 1.,
            bpm: 61.,
            ..Default::default()
        };
        let pulse = Mix {
            pulse: 1.,
            bpm: 126.,
            ..Default::default()
        };
        for _ in 0..16 {
            step(&mut score, quiet);
        }
        let plan = score.plan;
        let bias = score.arm(plan).unwrap();
        let mut preview = score.composer;
        let target = crate::pulse::Pulse::new(preview.next(), score.key, plan).signature();
        for _ in 0..16 {
            step(&mut score, quiet);
        }
        let hit = step(
            &mut score,
            Mix {
                bpm: 126. + bias,
                ..pulse
            },
        );
        assert_eq!(hit.h.ground as u32, (target >> 2) & 3);
        assert!(score.arm(plan).is_none());
        for _ in 1..16 {
            step(&mut score, pulse);
        }
        step(&mut score, quiet);
        assert_eq!(score.repeats(), 0.);
    }
}
