use super::*;
use crate::{
    circuit::Hands,
    instruments::Ensemble,
    synth::Wave,
    timbre::Casting,
    trace::{Output, Slot},
};

fn factory() -> Playlist {
    Playlist {
        bars: 48,
        blend: 16,
        count: 4,
        route: (1 << 16) | 228,
    }
}
fn set(seed: u32) -> (Pulse, Mix) {
    let (mut random, key) = crate::score::Score::opening(seed);
    let first = random.next();
    let list = factory();
    let mix = Mix {
        pulse: 1.,
        bpm: 126. + list.pace(first),
        energy: 0.6,
        light: 0.54,
        space: 0.56,
        variety: 0.70,
        ..Default::default()
    };
    (Pulse::new(first, key, list), mix)
}

#[test]
fn returning_line_keeps_its_register_even_when_the_bass_may_jump_an_octave() {
    // Exercise the planner, without synthesising an entire set. The
    // second note at seed 10237 used to move up from B flat to C.
    let plan = factory();
    let mut count = [0; 4];
    for seed in [10237, 5691, 15014].into_iter().chain(0..216) {
        let (mut band, m) = set(seed);
        let ground = band.current.development.ground;
        if ground == Ground::Cell {
            continue;
        }
        count[ground as usize] += 1;
        let mut subject = [[(0, 0, 0.); 16]; 2];
        for _ in 0..=band.current.map.sections[5].end + 1 {
            band.start_bar(m, plan);
            let t = band.current;
            let now = t.moment;
            if now.offset >= 2 || !(t.subject_entry(now.role) || now.role == Role::Recall) {
                continue;
            }
            let index = now.offset as usize;
            let notes = std::array::from_fn(|i| {
                band.manual.at(i as u8).map_or((0, 0, 0.), |k| {
                    let n = k.top();
                    (n.pitch, n.mark.units, n.seconds)
                })
            });
            if now.role == Role::Recall {
                assert_eq!(
                    subject[index],
                    notes,
                    "{seed} {ground:?} bar {}",
                    now.at + 1
                );
                for (i, note) in notes.iter().enumerate() {
                    if note.0 > 0 {
                        assert_eq!(band.lines.remembered[i], band.lines.source_bar + now.offset);
                    }
                }
            } else {
                assert_ne!(notes, [(0, 0, 0.); 16]);
                subject[index] = notes;
            }
        }
    }
    assert!(count[1..].iter().all(|n| *n > 10), "{count:?}");
}

#[test]
fn the_two_bar_call_returns_with_the_original_pitches_and_rests() {
    let mut entries = [0; 4];
    for seed in [
        15014, 11780, 5312, 4234, 19326, 1000, 7468, 13936, 24177, 13397, 23099, 10237, 5691, 56,
    ] {
        let (mut band, m) = set(seed);
        let tr = band.current;
        let map = tr.map;
        let g = tr.development.ground;
        assert!(tr.development.extended());
        entries[g as usize] += 1;
        let recall = map.sections[5].end;
        let span = tr.span(factory());
        assert_eq!(u32::from(map.sections[8].end), span);
        let mut head = [[0; 16]; 2];
        let mut hands = Hands::default();
        let mut prior = [[0; 3]; 2];
        let mut n_change = 0;
        for bar in 0..=recall + 3 {
            band.start_bar(m, factory());
            let now = band.current.moment;
            assert_eq!(now.at, bar);
            let s = band.sequence;
            assert_eq!((s.shaker | s.skins) & (s.harmony | s.figure), 0);
            assert_eq!(s.open & !s.hats, 0);
            if matches!(g, Ground::Pedal | Ground::Changes) {
                assert_eq!(s.harmony & s.figure, 0);
            }
            if g == Ground::Figure {
                // The lead and plucks share the eighths. The interleaved
                // sixteenths carry only their echo.
                assert_eq!((s.figure | s.harmony) & 0xaaaa, 0, "{seed} bar {bar}");
                if matches!(now.role, Role::Response | Role::Rise) && now.offset < 16 {
                    assert_eq!(s.harmony & !0x5101, 0);
                }
                if bar < 8 {
                    assert_eq!(s.bass | s.harmony | s.kick | s.hats | s.clap, 0);
                    assert_ne!(s.figure, 0);
                }
                if bar == 8 {
                    assert_eq!(s.bass, 1);
                    assert_eq!(band.lines.low[0].unwrap().0.mark.units, 64);
                }
                if bar == 9 {
                    assert_eq!(s.bass, 0);
                }
                if bar < tr.first_beat() {
                    assert_eq!(s.kick, 0);
                }
                if bar == tr.first_beat() {
                    assert_eq!(s.kick, 0x1111);
                }
            }
            let mut line = [0; 16];
            let mut active = [0; 2];
            for step in 0..16 {
                let mut slot = Slot::default();
                let e = band.step(step, m);
                band.describe(step, &e, &mut slot);
                band.ear(&mut slot, e.figure, step);
                let mut out = Output {
                    cast: Default::default(),
                    live: None,
                    slot: &mut slot,
                };
                out.pulse(e, &mut hands);
                for n in &slot.notes[..slot.h.events as usize] {
                    if n.row < 4. {
                        continue;
                    }
                    assert!(
                        band.chord.contains(n.note as i32),
                        "{seed} bar {bar} step {step}"
                    );
                    assert!(n.seconds > 0. && n.units > 0.);
                    let duration = slot.layers[..slot.h.voices as usize]
                        .iter()
                        .filter(|l| l.row == n.row && l.note == n.note)
                        .map(|l| l.gate.min(l.available))
                        .fold(0f32, f32::max);
                    assert!(
                        duration + 0.003 >= n.seconds,
                        "{seed} bar {bar} step {step}: instrument {} note {} available {duration} gate {}",
                        n.instrument,
                        n.note,
                        n.seconds
                    );
                    if n.row == 5. {
                        line[step as usize] = line[step as usize].max(n.note as u8);
                    }
                    if n.row == 7. {
                        // The bow sustains across bars. The extra hand
                        // clears its register only for the written gate.
                        let (at, duration) = if n.instrument == crate::instruments::club::BOW as f32
                        {
                            (0, 16)
                        } else {
                            (step, (n.units as usize).div_ceil(2))
                        };
                        assert!(band.manual.occupied(at, duration).clear(n.note as i32));
                        assert!(band.lines.other.occupied(at, duration).clear(n.note as i32));
                    }
                    if n.row == 5. || n.row == 6. {
                        let lane = n.row as usize - 5;
                        active[lane] += 1;
                        let current = n.note as u8;
                        if current != prior[lane][2] {
                            n_change += 1;
                        }
                        prior[lane].rotate_left(1);
                        prior[lane][2] = current;
                    }
                }
                if let Some(k) = band.lines.other.at(step) {
                    let n = k.top();
                    let guard = band
                        .manual
                        .occupied(step, usize::from(n.mark.units.div_ceil(2)) + 1);
                    assert!(guard.clear(n.pitch));
                }
            }
            if tr.subject_entry(now.role) && now.offset < 2 {
                assert_ne!(line, [0; 16]);
                head[now.offset as usize] = line;
            }
            if now.role == Role::Recall && now.offset < 2 {
                assert_eq!(line, head[now.offset as usize], "{seed} bar {bar}");
            }
            assert_ne!(
                s.kick | s.clap | s.hats | s.skins | s.bass | s.harmony | s.figure,
                0,
                "empty {seed} bar {bar}"
            );
        }
        assert!(n_change > 100);
    }
    assert!(entries[1..].iter().all(|&n| n >= 3));
}

#[test]
fn the_second_break_has_a_drum_answer_and_an_unaccompanied_piano_pickup() {
    for seed in [5691, 5312, 4234, 5256] {
        let (mut band, m) = set(seed);
        let mut drummed = false;
        for _ in 0..band.current.map.sections[5].end {
            band.start_bar(m, factory());
            let pos = band.current.moment;
            if pos.role != Role::Space {
                continue;
            }
            let s = band.sequence;
            if (2..=4).contains(&pos.left) {
                assert_eq!(s.bass | s.kick | s.harmony | s.figure, 0);
                assert_ne!(s.hats & 0x4444, 0);
                drummed |= s.clap.count_ones() > 2;
            } else if pos.left == 1 {
                assert!(drummed);
                assert_eq!(
                    s.bass | s.kick | s.skins | s.shaker | s.hats | s.clap | s.figure,
                    0
                );
                assert_eq!(s.harmony & 0x00ff, 0);
                assert!(s.harmony.count_ones() >= 3);
                for step in 8..16 {
                    if let Some(line) = band.manual.at(step) {
                        assert_eq!(line.notes.iter().flatten().count(), 1);
                    }
                }
            }
        }
        assert!(drummed);
    }
}

#[test]
fn extended_records_reach_the_next_deck_without_exhausting_voices() {
    let mut counts = [0; 6];
    let mut handovers = 0;
    let plan = factory();
    let mut joins = [[0; 4]; 4];
    for (id, seed) in [
        15014, 11780, 5312, 4234, 19326, 1000, 7468, 13936, 24177, 13397, 23099, 782357, 10237,
        5691, 5256, 357832,
    ]
    .into_iter()
    .enumerate()
    {
        let (mut band, m) = set(seed);
        let w = Wave::new([44100., 48000., 96000.][id % 3]);
        let mut ensemble = Ensemble::new(seed, &w);
        let mut hands = Hands::default();
        let mut casts = Casting::default();
        casts.begin(seed, 1, 2);
        let span = band.current.span(plan);
        let limit = if seed == 782357 { 480 } else { span + 260 };
        for index in 0..limit {
            if id.is_multiple_of(2) && index == span - 24 {
                band.vary(9935);
            }
            if index == span + 3 && id % 3 == 1 {
                band.vary(219);
            }
            band.start_bar(m, plan);
            let mask = band.chord.mask;
            ensemble.circuit.retain(mask, &w);
            casts.blend(seed, index + 1, band.incoming_age(), band.handoff() >> 8);
            if let Some(next) = band.next {
                if next.age == 0 {
                    joins[band.current.development.ground as usize]
                        [next.development.ground as usize] += 1;
                    assert_eq!(
                        band.current.map.sections[band.current.map.used as usize - 1].role,
                        Role::Mix
                    );
                    handovers += 1;
                }
                if next.development.ground == Ground::Figure && next.age == plan.blend - 1 {
                    assert!(band.sequence.figure.count_ones() >= 5);
                    assert_eq!(
                        band.sequence.clap | band.sequence.hats | band.sequence.bass,
                        0
                    );
                    assert_eq!(band.sequence.kick, 1);
                }
                if next.age == band.transition.swap(plan.blend) {
                    // In a compact cut the new bassist may enter on the upbeat.
                    // A sustained track takes the floor on the downbeat.
                    assert_ne!(band.sequence.bass, 0);
                    if band.lines.write {
                        assert_ne!(band.sequence.bass & 1, 0);
                    }
                    assert_ne!(band.sequence.kick & 1, 0);
                    assert_eq!(band.sequence.harmony | band.sequence.figure, 0);
                }
            }
            for step in 0..16 {
                let mut slot = Slot::default();
                let e = band.step(step, m);
                let mask = e.attacks();
                assert_eq!(u32::from(band.grid(8) >> step) & 1, mask >> 11 & 1);
                for row in 0..8 {
                    assert_eq!(u32::from(band.grid(row) >> step) & 1, mask >> row & 1);
                }
                band.describe(step, &e, &mut slot);
                band.ear(&mut slot, e.figure, step);
                let mut out = Output {
                    cast: casts.active,
                    live: Some((&mut ensemble, &w)),
                    slot: &mut slot,
                };
                out.pulse(e, &mut hands);
                assert_eq!(slot.h.rejected, 0.);
                if band.lines.write {
                    for n in slot
                        .notes
                        .iter()
                        .take(slot.h.events as usize)
                        .filter(|n| n.row >= 4.)
                    {
                        assert!(
                            slot.layers
                                .iter()
                                .take(slot.h.voices as usize)
                                .any(|l| l.note == n.note
                                    && l.row == n.row
                                    && l.gate.min(l.available) + 0.003 >= n.seconds),
                            "note ends early {seed} bar {index} step {step} row {} at {} for {} s",
                            n.row,
                            n.note,
                            n.seconds
                        );
                    }
                }
                for rank in slot.choices.iter().filter(|r| r.count > 0.) {
                    assert!(
                        slot.notes
                            .iter()
                            .any(|n| n.row == rank.row && n.note == rank.pitch)
                    );
                }
                let elapsed = crate::rhythm::span(step, 2, 60. / m.bpm, band.swing);
                for (held, high) in ensemble
                    .circuit
                    .occupancy((w.rate * elapsed) as u32)
                    .into_iter()
                    .zip(&mut counts)
                {
                    *high = held.max(*high);
                }
            }
        }
    }
    assert!(handovers > 20);
    assert!(joins[0][1..].iter().sum::<i32>() > 0);
    eprintln!("handoffs {handovers} patterns {joins:?}, peak occupancy {counts:?}");
}

#[test]
fn a_manual_cue_can_reach_a_long_record_on_the_same_clock_but_not_rewrite_an_authored_route() {
    for file in [false, true] {
        let (mut band, m) = set(782357);
        let mut list = factory();
        if file {
            list.route = 228;
            band = Pulse::new(789, 34, list);
        }
        band.start_bar(m, list);
        assert!(!band.current.development.extended());
        band.vary(10091);
        for _ in 0..=list.blend {
            band.start_bar(m, list);
        }
        assert!(band.next.is_none());
        assert_eq!(band.current.development.extended(), !file);
        assert_eq!(band.current.age, list.blend);
        if file {
            assert_eq!(band.cue_at, list.bars + 1);
        } else {
            assert_eq!(band.current.development.tempo, m.bpm as u8);
        }
    }
}

#[test]
fn a_two_bar_string_leaves_the_entire_written_line_free() {
    let mut sustained = 0;
    let mut strings = 0;
    for seed in [282, 10237, 56, 10645, 11780, 13936]
        .into_iter()
        .chain(0..256)
    {
        let (mut pulse, mix) = set(seed);
        if pulse.current.development.ground != Ground::Pedal {
            continue;
        }
        let mut bow = None;
        for _ in 0..pulse.current.map.sections[7].end {
            pulse.start_bar(mix, factory());
            let now = pulse.current.moment;
            let s = pulse.sequence;
            let Bar::Pedal(plan) = pulse.current.parts[pulse.current.age as usize % 4] else {
                panic!("missing score")
            };
            if let Some(note) = pulse.lines.bow.notes[0] {
                assert!(bow.is_none());
                strings += 1;
                bow = Some(note.pitch);
            }
            if let Some(pitch) = bow {
                assert!(
                    pulse.manual.occupied(0, 16).clear(pitch)
                        && pulse.lines.other.occupied(0, 16).clear(pitch),
                    "seed {seed} bar {} bow {pitch} pattern {} voicing {}",
                    now.at + 1,
                    pulse.current.development.pattern,
                    pulse.current.development.voicing
                );
                assert_eq!(s.figure, 0);
            }
            if now.offset % 2 == 1 {
                bow = None;
            }
            assert_eq!(
                [s.harmony, s.figure],
                plan.parts,
                "{seed} bar {}",
                now.at + 1
            );
            if s.figure != 0 {
                sustained += 1;
                assert!(s.figure.is_power_of_two());
                assert_eq!(s.harmony & (s.figure | s.figure << 2), 0);
                let step = s.figure.trailing_zeros() as u8;
                assert!(pulse.lines.other.at(step).unwrap().top().pitch <= 69);
                assert_eq!(
                    pulse.lines.other.at(step).unwrap().top().pitch,
                    pulse.chord.bass + plan.interval(step) + 12
                );
            }
        }
    }
    assert!(sustained > 100 && strings > 100);
}

#[test]
fn the_new_figure_grows_out_of_a_broken_pair_before_its_first_eight_strokes() {
    let (mut pulse, mix) = set(10237);
    let mut pickup = Vec::new();
    for _ in 0..pulse.current.development.span {
        pulse.start_bar(mix, factory());
        let Some(next) = pulse.next else { continue };
        assert_eq!(next.development.ground, Ground::Figure);
        let left = pulse.plan.blend - next.age;
        if left <= 4 {
            pickup.push(pulse.sequence.figure.count_ones());
        }
        if next.age == pulse.transition.swap(pulse.plan.blend) {
            assert_eq!(pulse.sequence.harmony | pulse.sequence.figure, 0);
        }
        if pulse.primary().development.ground == Ground::Figure {
            assert_eq!(pulse.sequence.clap, 0);
        }
    }
    assert_eq!(pickup, [2, 4, 6, 8]);
}

#[test]
fn several_entrances_share_time_and_leave_room_for_the_backbeat() {
    use std::collections::BTreeSet;
    let mut starts = BTreeSet::new();
    let mut lines = BTreeSet::new();
    for seed in [10237, 56, 282, 11780, 4, 48, 13936, 151] {
        let (mut p, m) = set(seed);
        assert_eq!(p.current.development.ground, Ground::Pedal);
        let mut rhythm = Vec::new();
        let mut theme = Vec::new();
        let mut foot = None;
        for i in 0..=11 {
            p.start_bar(m, factory());
            let s = p.sequence;
            assert_eq!(s.kick & s.bass, 0);
            assert_eq!(s.clap & (s.kick | s.hats), 0);
            assert_eq!(s.figure | p.lines.bow.at, 0);
            if s.kick != 0 && foot.is_none() {
                foot = Some(i);
            }
            if i < 8 {
                assert_eq!(s.harmony, 0);
                if s.clap != 0 {
                    assert_ne!(s.bass, 0);
                }
                rhythm.push((s.kick, s.clap, s.hats, s.bass));
            } else {
                let root = p.chord.bass;
                for step in 0..16 {
                    if let Some(k) = p.manual.at(step) {
                        theme.push((i, step, k.top().pitch - root, k.top().mark.units));
                    }
                }
            }
        }
        assert_eq!(foot, Some(p.current.first_beat()));
        starts.insert(rhythm);
        lines.insert(theme);
    }
    assert!(starts.len() >= 6);
    assert!(lines.len() >= 6);
}

#[test]
fn the_unaccompanied_bass_sustains_the_answer_but_leaves_the_pickup_clear() {
    let (mut p, mix) = set(1936384585);
    assert_eq!(p.current.development.ground, Ground::Pedal);
    assert_eq!(p.current.first_beat(), 2);
    p.start_bar(mix, factory());
    assert_eq!(p.sequence.kick, 0);
    assert_eq!(p.lines.low[0].unwrap().0.mark.units, 6);
    p.start_bar(mix, factory());
    assert_eq!(p.sequence.kick, 0);
    assert_eq!(p.sequence.bass, 0x0401);
    let head = p.lines.low[0].unwrap().0;
    let pickup = p.lines.low[10].unwrap().0;
    assert_eq!(head.pitch, pickup.pitch);
    assert_eq!((head.mark.units, pickup.mark.units), (12, 6));
    let beat = 60. / mix.bpm;
    assert!((1.4 * beat..1.5 * beat).contains(&head.seconds));
    p.start_bar(mix, factory());
    assert_ne!(p.sequence.kick & 1, 0);
}

#[test]
fn direct_eighths_leave_the_echo_a_space_and_move_the_weight_of_the_pair() {
    let (mut band, mix) = set(15014);
    band.start_bar(mix, factory());
    let head = band.lines.other.at(0).unwrap().top();
    let brush = band.lines.other.at(2).unwrap().top();
    assert_eq!((head.mark.units, brush.mark.units), (4, 2));
    assert!(head.level > brush.level && head.seconds > 2. * brush.seconds);
    assert!(band.lines.other.at(6).is_some());
    band.start_bar(mix, factory());
    assert!(band.lines.other.at(6).is_none());
    let quiet = band.lines.other.at(0).unwrap().top();
    let lift = band.lines.other.at(8).unwrap().top();
    assert!(quiet.level < lift.level && quiet.seconds < lift.seconds);
    assert!(band.lines.other.at(4).is_none());
    let held = band.lines.other.at(2).unwrap().top();
    assert!(held.seconds > head.seconds);
    assert_eq!(held.mark.units, 8);
}

#[test]
fn a_missing_pedal_accent_turns_back_into_the_tied_tone_without_filling_the_rest() {
    let (mut band, mix) = set(10237);
    for bar in 1..=162 {
        band.start_bar(mix, factory());
        if matches!(bar, 10 | 162) {
            assert!(band.manual.at(4).is_none());
            let notes = [0, 6, 8].map(|at| band.manual.at(at).unwrap().top());
            assert_eq!(notes.map(|n| n.pitch), [50, 48, 50]);
            assert_eq!(notes.map(|n| n.mark.units), [8, 4, 8]);
        }
    }
}

#[test]
fn a_piano_anticipation_carries_over_and_the_wind_shapes_its_first_run_after_a_rest() {
    let (mut band, mix) = set(5691);
    for bar in 1..=49 {
        band.start_bar(mix, factory());
        if bar == 3 {
            let late = band.manual.attacks.ilog2() as u8;
            let note = band.manual.at(late).unwrap().top();
            assert_eq!(note.mark.across, 17);
            assert!(band.manual.heard(16).left > 0.);
        }
        if bar == 4 {
            assert_eq!(band.manual.attacks, 0);
            assert!(band.manual.heard(0).left > 0.);
        }
    }
    let wind = &band.lines.other;
    let [entry, turn, rise, peak] = [2, 5, 6, 7].map(|i| wind.at(i).unwrap());
    assert_eq!(entry.from, 0);
    assert_eq!(turn.from, entry.top().pitch);
    assert_eq!(rise.from, turn.top().pitch);
    assert_eq!(peak.from, rise.top().pitch);
    assert!(turn.top().level < peak.top().level && rise.top().level < peak.top().level);
    assert!(peak.top().seconds > 0.5 && wind.at(10).is_none());
    assert_eq!(wind.at(12).unwrap().from, peak.top().pitch);
    for _ in 50..=57 {
        band.start_bar(mix, factory());
    }
    let reply = &band.lines.other;
    assert_eq!(reply.at(7).unwrap().top().pitch, peak.top().pitch);
    assert!(reply.at(7).unwrap().top().seconds < peak.top().seconds);
    assert!(reply.at(10).is_some());
}

#[test]
fn an_offbeat_keeps_time_without_covering_a_wind_run() {
    use crate::instruments::club::Hits;
    for seed in [5691, 4234, 5256] {
        let (mut band, mix) = set(seed);
        let (mut tips, mut edges) = (0, 0);
        for _ in 0..64 {
            band.start_bar(mix, factory());
            let wind = &band.lines.other;
            for s in [2, 6, 10, 14] {
                if band.sequence.hats & (1 << s) == 0 {
                    continue;
                }
                let open = band.sequence.open & (1 << s) != 0;
                let mut strike = Hits {
                    hat: Some((1., open)),
                    aperture: if open { 0.5 } else { 0.2 },
                    ..Default::default()
                };
                band.shape_hits(band.current, s, &mut strike);
                let level = strike.hat.unwrap().0;
                if (wind.attacks >> s) & 3 != 0 {
                    assert!(!open && strike.aperture < 0.24 && level > 0. && level < 0.75);
                    tips += 1;
                } else if open && wind.heard(s).left <= 0. {
                    assert!(strike.aperture > 0.24 && level > 0.75);
                    edges += 1;
                }
            }
        }
        assert!(tips > 0 && edges > 0, "{seed} {tips} {edges}");
    }
}
