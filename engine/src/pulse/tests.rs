use super::*;
use crate::harmony::bit;

fn plan(bars: u32, blend: u32) -> Playlist {
    Playlist {
        bars,
        blend,
        count: 4,
        route: 228,
    }
}
fn verify_hooks(track: Track, c: Chord, notes: [i32; 3]) {
    assert_eq!(track.keys & !track.written, 0);
    for s in 0..16 {
        if track.keys & (1 << s) != 0 {
            let mut original = track;
            original.keys = original.written;
            if track.style == Style::Minimal {
                let event = track.cell(s, c, None);
                assert_eq!(event, original.cell(s, c, None));
                assert!(c.contains(event.0), "{c:?} vs {event:?}");
                assert!((47..=70).contains(&event.0));
            } else {
                let response = track.answer(s, c, notes, None);
                assert_eq!(response, original.answer(s, c, notes, None));
                assert!(
                    response
                        .0
                        .into_iter()
                        .flatten()
                        .all(|n| c.contains(n) && (48..=78).contains(&n))
                );
            }
        }
        if track.bass & (1 << s) != 0 {
            let (n, weight, _) = track.low_note(s, c);
            let beats = phrasing::Part::bass(track, s, weight, None, false)
                .play(s, 1., track.swing)
                .seconds;
            assert!(c.contains(n) && (29..=52).contains(&n) && beats > 0. && weight > 0.);
        }
    }
}
#[test]
fn each_record_continues_its_own_phrase_after_the_mix() {
    let mut related = [0; 3];
    for seed in 1..=144 {
        let list = plan(
            [32, 48, 64, 96, 128][seed as usize % 5],
            [4, 8, 16][seed as usize % 3],
        );
        let mut p = Pulse::new(67073 * seed, 33 + (seed % 12) as i32, list);
        let mut prior = None;
        let mut last_chord = None;
        let mut patterns = std::collections::BTreeSet::new();
        for bar in 0..list.bars * 5 {
            let m = Mix {
                variety: (seed % 13) as f32 / 12.,
                ..Mix::default()
            };
            p.start_bar(m, list);
            let c = p.chord;
            let offset = bar % list.bars;
            let index = bar / list.bars;
            let mixing = offset >= list.bars - list.blend;
            assert_eq!(p.current.style, list.style(index));
            assert_eq!(p.next.is_some(), mixing);
            assert_eq!(
                p.current.age,
                offset + if index == 0 { 0 } else { list.blend }
            );
            if offset == 0 {
                if index > 0 {
                    assert!(patterns.len() >= 4, "no development at {seed} {index}");
                }
                patterns.clear();
            }
            let lead = p.primary();
            if !mixing {
                patterns.insert((lead.keys, lead.bass, c.bass));
            }
            assert_eq!(
                lead.style,
                if p.cross >= 0.5 {
                    list.style(index + 1)
                } else {
                    list.style(index)
                }
            );
            let upper = p.upper();
            assert_eq!(upper.direction(), lead.direction());
            assert!((27..=33).contains(&lead.kick_note()));
            assert!(lead.chord(5).contains(lead.kick_note()));
            assert_eq!(p.sequence.harmony & p.sequence.figure, 0);
            assert_eq!(
                p.sequence.skins & (p.sequence.harmony | p.sequence.figure),
                0
            );
            assert!(p.sequence.figure.count_ones() <= 3);
            assert_eq!(p.sequence.harmony, p.form.attacks(&upper));
            assert_eq!(p.sequence.bass, lead.bass);
            if let Some(reply) = p.form.response {
                let (step, source) = (reply.at, reply.source);
                assert!(!mixing);
                assert_eq!(upper.keys & (1 << step), 0);
                assert_ne!(upper.keys & (1 << source), 0);
                let heard = p
                    .manual
                    .at(source)
                    .unwrap()
                    .notes
                    .iter()
                    .flatten()
                    .map(|n| n.pitch)
                    .max()
                    .unwrap();
                let (style, pitch, _) = p.form.reply(step, upper.style, c, heard).unwrap();
                assert_eq!(
                    p.manual
                        .at(step)
                        .unwrap()
                        .notes
                        .iter()
                        .flatten()
                        .next()
                        .unwrap()
                        .pitch,
                    pitch
                );
                assert!(c.contains(pitch));
                assert_eq!(style, upper.style);
            }
            assert!(
                p.notes.iter().all(|n| c.contains(*n)),
                "{c:?} {:?}",
                p.notes
            );
            assert!(p.notes[0] >= 48 && p.notes[2] <= 75);
            assert!(p.notes[1] - p.notes[0] >= 3 && p.notes[2] - p.notes[1] >= 2);
            if let Some(next) = p.next {
                let age = offset + list.blend - list.bars;
                assert!(p.current.keys == 0 || next.keys == 0);
                assert_ne!(p.current.bass == 0, next.bass == 0);
                assert_ne!(lead.bass, 0);
                let split = p.transition.harmony(list.blend);
                assert!((1..list.blend).contains(&split));
                assert_ne!(split, p.transition.swap(list.blend));
                assert_eq!(p.incoming_harmony(), age >= split);
                assert_eq!(
                    upper.program,
                    if age >= split {
                        next.program
                    } else {
                        p.current.program
                    }
                );
                assert_eq!(next.style, list.style(index + 1));
                assert_eq!(next.age, age);
                assert_eq!(p.cross > 0.5, age >= p.transition.swap(list.blend));
                if let Some(previous) = prior {
                    assert!(p.cross > previous);
                }
                prior = Some(p.cross);
                if age == p.transition.swap(list.blend) {
                    assert_eq!(bit(c.bass), bit(next.key + 9));
                    let old: u16 = last_chord.unwrap();
                    assert!((old & c.mask).count_ones() >= 3);
                    related[match (next.key - p.current.key).rem_euclid(12) {
                        0 => 0,
                        5 => 1,
                        7 => 2,
                        _ => unreachable!(),
                    }] += 1;
                }
                verify_hooks(next, c, p.notes);
            } else {
                prior = None;
            }
            verify_hooks(p.current, c, p.notes);
            last_chord = Some(c.mask);
        }
    }
    assert!(related.iter().all(|n| *n > 0));
}

#[test]
fn queued_record_and_edited_route_wait_for_the_current_crossfade() {
    let mut original = plan(48, 16);
    let mut p = Pulse::new(1, 39, original);
    p.start_bar(Mix::default(), original);
    p.vary(14);
    p.start_bar(Mix::default(), original);
    assert_eq!(p.next.unwrap().style, Style::Dub);
    p.vary(144);
    original.route = 3;
    original.count = 1;
    for _ in 1..16 {
        p.start_bar(Mix::default(), original);
        assert_eq!(p.next.unwrap().style, Style::Dub);
    }
    p.start_bar(Mix::default(), original);
    assert_eq!(p.current.style, Style::Dub);
    assert_eq!(p.next.unwrap().style, Style::House);
    for _ in 0..16 {
        p.start_bar(Mix::default(), original);
    }
    assert!(p.next.is_none());
    assert_eq!(p.current.style, Style::House);
}

#[test]
fn single_style_stays_recognisable_while_the_set_changes() {
    let plan = Playlist {
        bars: 32,
        blend: 8,
        count: 1,
        route: 1,
    };
    let mut music = Pulse::new(782357, 38, plan);
    let mut heard = std::collections::BTreeSet::new();
    let mut changes = std::collections::BTreeSet::new();
    let mut last = std::collections::VecDeque::new();
    for _ in 0..(32 * 96) {
        music.start_bar(
            Mix {
                variety: 0.7,
                ..Mix::default()
            },
            plan,
        );
        assert_eq!(music.primary().style, Style::Dub);
        if let Some(next) = music.next
            && next.age == 0
        {
            let p = next.program;
            assert!(!last.contains(&(music.transition as u8)));
            last.push_back(music.transition as u8);
            if last.len() > 4 {
                last.pop_front();
            }
            heard.insert((p.tone, p.kit, p.form, p.rhythm, p.motif));
            changes.insert(music.transition as u8);
        }
    }
    assert_eq!(changes.len(), 6);
    assert!(heard.len() >= 94);
}

#[test]
fn print_set_map_for_listening() {
    let mut r = Random::new(782357);
    let key = r.choose(&[34, 36, 38, 39, 41, 43]);
    let list = plan(48, 16);
    let mut music = Pulse::new(r.next(), key, list);
    let mix = Mix {
        energy: 0.60,
        variety: 0.70,
        light: 0.54,
        pulse: 1.,
        bpm: 126.,
        ..Mix::default()
    };
    let at = |bar: u32| bar as f64 * 240. / mix.bpm as f64;
    let mut handoffs = vec![];
    for bar in 0..215 {
        music.start_bar(mix, list);
        if let Some(b) = music.next
            && b.age == 0
        {
            let keys = bar + music.transition.harmony(list.blend);
            let bass = bar + music.transition.swap(list.blend);
            let figure = bar + music.transition.figure(list.blend);
            handoffs.push([bar, keys, bass, figure]);
            println!(
                "set: {:.1}s {:?} -> {:?} ({:?}), harmony {:.1}s, bass {:.1}s, figure {:.1}s",
                at(bar),
                music.current.style,
                b.style,
                music.transition,
                at(keys),
                at(bass),
                at(figure)
            );
        }
    }
    assert_eq!(
        handoffs,
        [
            [32, 40, 44, 36],
            [80, 88, 84, 92],
            [128, 132, 136, 140],
            [176, 188, 184, 180]
        ]
    );
}

// Capture real events without constructing a single instrument. Varying
// articulation may not hide a repeated rhythm from this comparison.
fn performed_bar(p: &mut Pulse, list: Playlist, m: Mix) -> (u16, u16) {
    p.start_bar(m, list);
    let mut low = 0;
    let mut high = 0;
    let mut figure = 0;
    for step in 0..16 {
        let events = p.step(step, m);
        let kick = events.beats.kick.is_some();
        assert_eq!(kick, p.sequence.kick & (1 << step) != 0);
        assert!(!kick || step.is_multiple_of(2));
        if p.next.is_some() {
            assert_eq!(step.is_multiple_of(4), kick);
        }
        if let Some(bass) = events.bass {
            let note = bass.note;
            assert!(p.chord.contains(note.pitch));
            low |= 1 << step;
        }
        if let Some(arp) = events.figure {
            assert!(events.keys.is_none());
            assert!(!matches!(events.beats.hat, Some((_, true))));
            assert_eq!(arp.notes.iter().flatten().count(), 1);
            for n in arp.notes.iter().flatten() {
                assert!(p.chord.contains(n.pitch) && (43..=68).contains(&n.pitch));
                assert!(n.seconds.is_finite() && n.seconds > 0. && n.level > 0.);
            }
            figure |= 1 << step;
        }
        if let Some(keys) = events.keys {
            assert!(!matches!(events.beats.hat, Some((_, true))));
            let notes = keys.notes.iter().flatten();
            assert!((1..=3).contains(&notes.clone().count()));
            for n in notes {
                assert!(p.chord.contains(n.pitch) && (47..=80).contains(&n.pitch));
                assert!(n.seconds.is_finite() && n.seconds > 0. && n.level > 0.);
            }
            high |= 1 << step;
        }
    }
    assert_eq!(p.primary().bass, low);
    assert_eq!(p.form.attacks(&p.upper()), high);
    assert_eq!(p.sequence.figure, figure);
    (low, high)
}

#[test]
fn openings_in_forty_sets() {
    use std::collections::BTreeSet;
    let m = Mix {
        energy: 0.6,
        light: 0.54,
        bpm: 120.,
        pulse: 1.,
        variety: 0.7,
        ..Default::default()
    };
    for (name, route, count) in [
        ("minimal", 0, 1),
        ("dub", 1, 1),
        ("deep", 2, 1),
        ("house", 3, 1),
        ("set", 228, 4),
    ] {
        let list = Playlist {
            route,
            count,
            ..plan(48, 16)
        };
        let mut variations = 0;
        for seed in [
            782357, 614971, 291184, 89581, 1437678, 17464822, 453831, 9471125,
        ] {
            let mut r = Random::new(seed);
            let key = r.choose(&[34, 36, 38, 39, 41, 43]);
            let seed = r.next();
            let mut p = Pulse::new(seed, key, list);
            let mut control = Pulse::new(seed, key, list);
            let mut heard = BTreeSet::new();
            for _ in 0..96 {
                // Same score with no memory of earlier openings.
                control.openings = opening::Openings::default();
                let mut written = [(0, 0); 8];
                let mut played = written;
                for bar in 0..48 {
                    let prior = performed_bar(&mut control, list, m);
                    let now = performed_bar(&mut p, list, m);
                    assert_eq!(p.chord, control.chord);
                    assert_eq!(p.title(), control.title());
                    assert_eq!(p.primary().program, control.primary().program);
                    if bar < 8 {
                        written[bar] = prior;
                        played[bar] = now;
                    }
                    if matches!(bar, 4..=6 | 20..=22) {
                        assert_eq!(prior.0.count_ones(), now.0.count_ones());
                        assert_eq!(prior.0.trailing_zeros(), now.0.trailing_zeros());
                        assert_eq!(prior.0 & 0x1111, now.0 & 0x1111);
                        assert_eq!(now.0 & !prior.0 & now.1, 0);
                        assert!(now.1.count_ones() <= prior.1.count_ones());
                    } else {
                        assert_eq!(prior, now);
                    }
                }
                assert_eq!(heard.contains(&written), written != played);
                variations += usize::from(written != played);
                assert!(heard.insert(played), "{name}, seed {seed}");
            }
        }
        assert!(variations > 0);
        println!("{name}: {variations} rephrased, 768 openings checked");
    }
}

#[test]
fn answer_notes_remain_reachable_over_the_entire_keyboard() {
    let list = plan(48, 16);
    for key in 33..45 {
        let tr = Pulse::new(728, key, list).current;
        for degree in [0, 1, 3, 4, 5] {
            let chord = tr.chord(degree);
            for pitch in 47..=78 {
                if chord.contains(pitch) {
                    for distance in [-3, 3] {
                        let to = form::neighbour(chord, pitch, distance, Style::House).note();
                        if pitch <= 70 {
                            let solo =
                                form::neighbour(chord, pitch, distance, Style::Minimal).note();
                            assert!(chord.contains(solo) && (47..=70).contains(&solo));
                            assert!((1..=5).contains(&(solo - pitch).abs()));
                        }
                        assert!(chord.contains(to));
                        assert!((1..=5).contains(&(to - pitch).abs()));
                    }
                }
            }
        }
    }
}

#[test]
fn published_dub_comparison_matches_every_scheduled_note() {
    let guide = include_str!("../../../docs/composition.md");
    let list = Playlist {
        route: 1,
        count: 1,
        ..plan(48, 16)
    };
    let m = Mix {
        energy: 0.6,
        light: 0.54,
        bpm: 120.,
        pulse: 1.,
        variety: 0.7,
        ..Default::default()
    };
    let mut r = Random::new(432322);
    let key = r.choose(&[34, 36, 38, 39, 41, 43]);
    let seed = r.next();
    let mut music = Pulse::new(seed, key, list);
    let mut control = Pulse::new(seed, key, list);
    let mut first = [(0, 0); 8];
    let mut candidate = first;
    let mut response = first;
    let mut altered = [0; 8];
    let mut rows = Vec::new();
    for absolute in 0..(11 * 48) {
        music.start_bar(m, list);
        let (track, bar) = (1 + absolute / 48, 1 + absolute % 48);
        if bar == 1 {
            control.openings = opening::Openings::default();
        }
        let raw = performed_bar(&mut control, list, m);
        assert_eq!(music.chord, control.chord);
        if bar <= 8 && matches!(track, 2 | 11) {
            let slot = bar as usize - 1;
            let played = (music.sequence.bass, music.sequence.harmony);
            if track == 2 {
                first[slot] = played;
            } else {
                candidate[slot] = raw;
                response[slot] = played;
                altered[slot] = music.history;
                if music.history > 0 {
                    assert_eq!(music.openings.repeated, 2);
                    assert_eq!(music.openings.track, 11);
                }
            }
        }
        let take = matches!(track, 2 | 11) && (5..=7).contains(&bar);
        let mut bass = Vec::new();
        let mut keys = Vec::new();
        for step in 0..16 {
            let events = music.step(step, m);
            if take {
                let pos = step + 1;
                if let Some(bass_note) = events.bass {
                    let n = bass_note.note;
                    bass.push(format!("{pos}={}", n.pitch));
                }
                if let Some(k) = events.keys {
                    let chord: Vec<_> = k
                        .notes
                        .iter()
                        .flatten()
                        .map(|n| n.pitch.to_string())
                        .collect();
                    keys.push(format!("{pos}={}", chord.join(",")));
                }
            }
        }
        if take {
            rows.push(format!(
                "| {track} | {bar} | {} | {} |",
                bass.join(" "),
                keys.join(" ")
            ));
        }
    }
    assert_eq!(first, candidate);
    assert_eq!(altered, [0, 0, 0, 0, 3, 3, 3, 0]);
    for i in 0..8 {
        assert_eq!(candidate[i].0 != response[i].0, (4..=6).contains(&i));
        assert_eq!(candidate[i].1 != response[i].1, (4..=6).contains(&i));
    }
    assert_eq!(rows.len(), 6);
    assert!(guide.contains(&rows.join("\n")), "{rows:#?}");
}

#[test]
fn the_announced_first_kick_follows_the_performed_call_and_the_mixed_deck_keeps_its_meter() {
    use std::collections::BTreeSet;
    let mut seen: [BTreeSet<u16>; 4] = Default::default();
    let mut voices = BTreeSet::new();
    let mut kits = BTreeSet::new();
    let mut keys: [BTreeSet<i32>; 4] = Default::default();
    let mut movements = BTreeSet::new();
    for i in 1..=8192 {
        let list = Playlist {
            route: (1 << 16) | 228,
            ..plan(48, 16)
        };
        let seed = Random::at(0x315124, i, 9).next();
        let mut p = Pulse::new(seed, 36, list);
        let m = Mix {
            pulse: 1.,
            energy: 0.6,
            bpm: 126. + list.pace(seed),
            variety: 0.7,
            ..Default::default()
        };
        let tr = p.current;
        let style = tr.style as usize;
        voices.insert(tr.keyboard() as u8);
        kits.insert(tr.kit());
        movements.insert((tr.style as u8, p.entrance as u8));
        let mut first = None;
        // A delayed beat can arrive after the twenty-fourth bar.
        for bar in 0..4u16.max(1 + p.first_kick / 16) {
            p.start_bar(m, list);
            if bar == 0 {
                keys[style].insert(p.chord.bass);
                let onset = p.sequence;
                if !tr.development.extended()
                    && matches!(
                        p.entrance,
                        entrance::Entrance::Wide | entrance::Entrance::Echo
                    )
                {
                    // Both intros used to expose the chord on its own.
                    assert_ne!(onset.bass & 0x7, 0);
                    assert_ne!(onset.hats & 0x4, 0);
                }
                assert_ne!(
                    (onset.kick | onset.harmony | onset.bass | onset.figure) & 1,
                    0,
                    "silent attack {seed}"
                );
            }
            for step in 0..16u8 {
                let event = p.step(step, m);
                if event.beats.kick.is_some() {
                    first.get_or_insert(bar * 16 + u16::from(step));
                }
                if let Some(k) = event.keys {
                    for n in k.notes.iter().flatten() {
                        let min = if tr.development.extended() { 41 } else { 47 };
                        assert!(p.chord.contains(n.pitch) && (min..=80).contains(&n.pitch));
                    }
                }
            }
        }
        assert_eq!(first, Some(p.first_kick));
        seen[style].insert(p.first_kick);
        p.vary(i);
        p.start_bar(m, list);
        if tr.development.ground == crate::development::Ground::Pedal {
            assert_ne!(p.sequence.kick & 1, 0);
        } else {
            assert_eq!(p.sequence.kick, 0x1111);
        }
    }
    assert_eq!(movements.len(), 32);
    assert_eq!(kits.len(), 16);
    assert_eq!(voices.len(), 22);
    assert!(voices.contains(&(crate::instruments::club::Patch::Pearl as u8)));
    assert!(voices.contains(&(crate::instruments::club::Patch::FeltPulse as u8)));
    for i in 0..4 {
        assert!(seen[i].len() >= 4);
        assert!(keys[i].len() >= 3);
    }
    eprintln!("8192 launches, kick slots {seen:?}, first roots {keys:?}");
}
