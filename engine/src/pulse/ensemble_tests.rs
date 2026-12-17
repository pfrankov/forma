//! Checks use the actual scheduled notes, not the requested mask alone.
use super::*;
use crate::instruments::club::Detail;

#[test]
fn grids_share_actual_phrases_and_each_deck_changes_in_three_stages() {
    let mut held = [0; 4];
    let mut sounding = [0; 4];
    let mut floor = [0; 4];
    let mut bars = [0; 4];
    let mut breaks = [0; 4];
    let mut close = [0; 4];
    let mut changes = [false; 6];
    for seed in 1..=96 {
        let plan = Playlist {
            bars: [32, 48, 64, 96, 128][seed % 5],
            blend: [4, 8, 16][seed % 3],
            count: 4,
            route: if seed % 2 == 0 { 228 } else { 27 },
        };
        let mut p = Pulse::new(57201 * seed as u32, 33 + (seed % 12) as i32, plan);
        let m = Mix {
            bpm: [110., 120., 132.][seed % 3],
            energy: 0.60,
            light: 0.54,
            variety: 0.7,
            ..Mix::default()
        };
        let mut exchange = [0; 3];
        let mut time = 0f64;
        let mut held_notes: [Vec<(i32, f64)>; 2] = Default::default();
        for _ in 0..plan.bars * 5 {
            p.start_bar(m, plan);
            let grid = p.sequence;
            let style = p.upper().style as usize;
            let steady = p.next.is_none();
            if let Some(n) = p.next {
                let owners = [p.incoming_harmony(), p.cross >= 0.5, p.incoming_figure()];
                if n.age == 0 {
                    exchange = [0; 3];
                }
                for i in 0..3 {
                    if owners[i] && exchange[i] == 0 {
                        exchange[i] = n.age;
                    }
                }
                if n.age + 1 == plan.blend {
                    exchange.sort_unstable();
                    assert_eq!(
                        exchange,
                        [plan.blend / 4, plan.blend / 2, plan.blend * 3 / 4]
                    );
                    changes[p.transition as usize] = true;
                }
            }
            assert_eq!(
                grid.skins & (grid.harmony | grid.figure | grid.kick | grid.clap),
                0
            );
            assert_eq!(
                grid.shaker
                    & (grid.hats | grid.skins | grid.clap | grid.kick | grid.harmony | grid.figure),
                0
            );
            assert!((grid.skins | grid.shaker).count_ones() <= 4);
            assert_eq!(grid.echo_accents & !(grid.skins | grid.shaker), 0);
            assert_eq!(grid.figure & (1 << 15), 0);
            // A supporting part can never reveal the answer to a suspension,
            // start a sentence on its own or announce the next harmony.
            if p.refrain.origin() != 0 || p.refrain.edit == refrain::Edit::Resolve {
                assert_eq!(grid.figure, 0);
            }
            assert_eq!(
                grid.reply.source > 0,
                grid.figure != 0,
                "unattached answer, seed {seed} bar {}",
                p.bar
            );
            if grid.figure != 0 {
                let from = grid.reply.source - 1;
                let at = grid.figure.trailing_zeros() as u8;
                assert_eq!(grid.figure.count_ones(), 1);
                assert_eq!(grid.reply.target, at);
                assert!(from < at && at - from <= 3);
                let top = p.manual.at(from).unwrap().top();
                let voice = p.support.unwrap();
                assert_eq!(voice.notes.iter().flatten().count(), 1);
                let n = voice.top();
                let elapsed = crate::rhythm::span(from, 2 * (at - from), 60. / m.bpm, p.swing);
                assert!(elapsed + n.seconds <= top.seconds + 1e-5);
                assert!(matches!(top.pitch - n.pitch, 3 | 4 | 5 | 7 | 8 | 9));
                assert_eq!(voice.ranks[0].original, top.pitch as f32);
            }
            if grid.held != 0 {
                assert!(grid.harmony == 0 && grid.figure == 0);
                assert!(p.chord.contains(p.upper().subject.sung[0]));
                assert!(!p.form.rest);
            }
            assert_eq!(grid.open, grid.hats & grid.wanted & !grid.accents());
            if p.form.rest && grid.harmony == 0 {
                assert_eq!(grid.figure, 0);
                assert_ne!(grid.bass, 0);
                assert_ne!(grid.kick, 0);
            }
            let mut measured = [0u16; 8];
            let mut overlap = false;
            for s in 0..16 {
                let e = p.step(s, m);
                let current = [
                    e.beats.kick.is_some(),
                    e.beats.hat.is_some(),
                    e.beats.hat.is_some_and(|(_, open)| open),
                    e.beats.clap.is_some(),
                    matches!(e.beats.detail, Some(Detail::Tap(_))),
                    matches!(e.beats.detail, Some(Detail::Pickup(_))),
                    e.keys.is_some(),
                    e.figure.is_some(),
                ];
                for (mask, on) in measured.iter_mut().zip(current) {
                    if on {
                        *mask |= 1 << s;
                    }
                }
                assert!(!current[6] || !current[7]);
                assert_eq!(grid.bass & (1 << s) != 0, e.bass.is_some());
                for lane in &mut held_notes {
                    lane.retain(|&(_, until)| until > time);
                }
                for (i, k) in [e.keys, e.figure].into_iter().enumerate() {
                    if let Some(keys) = k {
                        for n in keys.notes.iter().flatten() {
                            assert!(p.chord.contains(n.pitch));
                            for &(other, until) in &held_notes[1 - i] {
                                if until > time {
                                    overlap = true;
                                    if crate::harmony::distance(other, n.pitch) <= 1 {
                                        close[style] += 1;
                                    }
                                }
                            }
                            held_notes[i].push((n.pitch, time + f64::from(n.seconds)));
                        }
                    }
                }
                time += 15. / f64::from(m.bpm)
                    * f64::from(if s % 2 == 0 {
                        1. + p.swing
                    } else {
                        1. - p.swing
                    });
            }
            assert_eq!(
                measured,
                [
                    grid.kick,
                    grid.hats,
                    grid.open,
                    grid.clap,
                    grid.skins,
                    grid.shaker,
                    grid.harmony,
                    grid.figure
                ]
            );
            if steady {
                bars[style] += 1;
                sounding[style] += i32::from(grid.harmony != 0 && grid.figure != 0);
                floor[style] +=
                    i32::from(grid.harmony | grid.figure == 0 && grid.kick != 0 && grid.bass != 0);
                held[style] += i32::from(overlap);
                breaks[style] += i32::from(grid.relax);
            }
        }
    }
    println!(
        "bars {bars:?}, both lines {sounding:?}, sounding at once {held:?}, breaks {breaks:?}, unisons or semitones including octave shifts {close:?}"
    );
    for i in 0..4 {
        // Two upper parts together are a highlight. Allow roughly one
        // or two such bars per eight, with actual overlap in the majority.
        assert!(sounding[i] * 8 > bars[i] && sounding[i] * 3 < bars[i]);
        assert!(held[i] <= sounding[i] + bars[i] / 20);
        assert!(held[i] * 2 > sounding[i]);
        // Whole bars must also belong to the rhythm section alone.
        assert!(
            floor[i] * 5 >= bars[i] && floor[i] * 3 < 2 * bars[i],
            "{floor:?}"
        );
        assert!(breaks[i] > 0);
    }
    assert_eq!(changes, [true; 6]);
    assert_eq!(close, [0; 4]);
}

#[test]
fn no_pool_exhaustion_in_slow_or_dense_sets() {
    use crate::{circuit::Circuit, synth::Wave};
    let mut high = [0; 6];
    for seed in 1..=36u32 {
        let plan = Playlist {
            bars: 32,
            blend: [4, 8, 16][seed as usize % 3],
            count: 4,
            route: if seed % 2 == 0 { 228 } else { 27 },
        };
        let mut p = Pulse::new(39187 * seed, 33 + (seed % 12) as i32, plan);
        let mut rack = Circuit::default();
        let mut hands = crate::circuit::Hands::default();
        let w = Wave::new([44100., 48000., 96000.][(seed / 3 % 3) as usize]);
        let m = Mix {
            bpm: if seed % 4 == 0 { 96. } else { 140. },
            energy: 1.,
            light: 1.,
            variety: 1.,
            ..Mix::default()
        };
        for _ in 0..plan.bars * 10 {
            p.start_bar(m, plan);
            rack.retain(p.chord.mask, &w);
            for step in 0..16 {
                hands.step(
                    p.step(step, m),
                    &mut crate::circuit::Rack {
                        cast: Default::default(),
                        live: Some((&mut rack, w.rate)),
                        slot: &mut Default::default(),
                    },
                );
                let dt = 15. / m.bpm
                    * (if step % 2 == 0 {
                        1. + p.swing
                    } else {
                        1. - p.swing
                    });
                for (slot, current) in high.iter_mut().zip(rack.occupancy((w.rate * dt) as u32)) {
                    *slot = (*slot).max(current);
                }
            }
        }
        rack.occupancy((w.rate * 3.) as u32);
        assert_eq!(rack.occupancy(0), [0; 6]);
    }
    println!("peak bass, keys, figure, kick, hats and details {high:?}");
    assert!(high.into_iter().all(|v| v > 0));
}

#[test]
fn the_selected_accent_is_a_playable_hold_not_a_second_attack() {
    use crate::{
        circuit::Hands,
        direction::Action,
        rhythm::{Art, span},
        trace::{Output, Slot},
    };
    use phrasing::Hand;
    let mut styles = [0; 4];
    let mut rows = [0; 2];
    let (mut over, mut shifted) = (0, 0);
    let mut widths = [0; 33];
    let mut least = (f32::MAX, 0, 0, 0, 0);
    let mut count = 0;
    for seed in 1..=96 {
        let plan = Playlist {
            bars: 48,
            blend: [4, 8, 16][seed % 3],
            count: 4,
            route: if seed % 2 == 0 { 228 } else { 27 },
        };
        let mut p = Pulse::new(57201 * seed as u32, 33 + (seed % 12) as i32, plan);
        let m = Mix {
            bpm: [96., 96., 126., 140., 112.][seed % 5],
            pulse: 1.,
            energy: 0.6,
            light: 0.54,
            variety: 0.7,
            ..Mix::default()
        };
        let mut hands = Hands::default();
        let mut across = None;
        for bar in 0..plan.bars * 5 {
            p.start_bar(m, plan);
            if let Some(pitch) = across.take() {
                assert!(
                    p.chord.contains(pitch),
                    "new harmony, seed {seed} bar {bar} pitch {pitch}"
                );
                assert_eq!(p.sequence.bass & 1, 0);
            }
            let accent = p.accent;
            if let Some(a) = accent {
                assert!(p.next.is_none() && !p.form.low_only);
                assert_ne!(p.upper().direction().action, Action::Space);
                assert!(matches!(a.at % 4, 2 | 3));
                assert!(a.beat == 16 || a.resolve > a.beat);
                if a.moved {
                    assert_eq!(a.hand, Hand::High);
                    assert_eq!(a.at + 1, a.beat);
                    assert!(p.form_masks[1] & (1 << a.beat) != 0);
                    shifted += 1;
                }
                styles[p.upper().style as usize] += 1;
                rows[usize::from(a.hand == Hand::High)] += 1;
                over += usize::from(a.beat == 16);
            }
            let mut attacks = 0;
            for s in 0..16 {
                let mut slot = Slot::default();
                Output {
                    cast: Default::default(),
                    live: None,
                    slot: &mut slot,
                }
                .pulse(p.step(s, m), &mut hands);
                let mut picked = false;
                for n in &slot.notes[..slot.h.events as usize] {
                    if n.row < 4. {
                        continue;
                    }
                    assert!(n.units > 0. && n.seconds > 0.);
                    widths[n.units as usize] += 1;
                    if let Some(a) = accent {
                        let row = if a.hand == Hand::High { 5. } else { 4. };
                        if n.row == row {
                            assert!(s <= a.at || s > a.beat);
                        }
                    }
                    if n.art != Art::Sync as u8 as f32 {
                        assert_eq!(n.across, 0.);
                        continue;
                    }
                    let a = accent.unwrap();
                    picked = true;
                    count += 1;
                    assert_eq!(n.across, (a.beat + 1) as f32);
                    assert_eq!(s, a.at);
                    assert_eq!(n.row, if a.hand == Hand::High { 5. } else { 4. });
                    let bound = span(s, 2 * (a.beat - s), 60. / m.bpm, p.swing);
                    let room = slot.layers[..slot.h.voices as usize]
                        .iter()
                        .filter(|l| l.row == n.row && l.note == n.note)
                        .map(|l| l.delay + l.gate.min(l.available))
                        .fold(0., f32::max);
                    if room - bound < least.0 {
                        least = (room - bound, seed, bar, s, n.note as i32);
                    }
                    assert!(n.seconds > bound);
                    if a.beat == 16 {
                        across = Some(n.note as i32);
                    }
                }
                attacks += usize::from(picked);
            }
            assert_eq!(attacks, usize::from(accent.is_some()));
        }
    }
    println!(
        "styles {styles:?}, rows {rows:?}, moved {shifted}, over {over}, {count} tones, shortest margin {least:?}, lengths {widths:?}"
    );
    assert!(least.0 > 0.020);
    assert!(over > 0 && shifted > 0 && rows.into_iter().chain(styles).all(|x| x > 0));
    for v in [1, 2, 3, 4, 6, 8, 12] {
        assert!(widths[v] > 0);
    }
}

#[test]
fn the_same_clock_links_the_arrangement_both_hands_and_the_bass() {
    use super::refrain::Edit;
    let mut edits = [0_u32; 7];
    let mut bass_links = 0;
    let mut unisons = 0;
    let mut extended = [0; 4];
    let mut passages = 0;
    let mut replies = 0;
    for seed in 1..=60_u32 {
        let plan = Playlist {
            bars: [32, 48, 64, 96, 128][seed as usize % 5],
            blend: [4, 8, 16][seed as usize % 3],
            count: 4,
            route: 228,
        };
        let mut p = Pulse::new(15337 * seed, 33 + (seed % 12) as i32, plan);
        let m = Mix {
            bpm: 126.,
            pulse: 1.,
            energy: 0.62,
            variety: 0.70,
            ..Default::default()
        };
        let mut prior = None;
        let mut question = None;
        let mut arrive = None;
        let mut heard = [0u8; 16];
        for _ in 0..plan.bars * 5 {
            p.start_bar(m, plan);
            if let Some(root) = arrive.take() {
                assert_eq!(p.chord.bass, root);
            }
            let written = p.current.moment;
            if written.at == 0 {
                if let Some(last) = prior {
                    assert!(!p.current.map.same_form(&last));
                }
                prior = Some(p.current.map);
                heard.fill(0);
            }
            let form = p.refrain.edit;
            edits[form as usize] += 1;
            if let Some(bar) = question
                && written.at == bar + 2
            {
                assert_eq!(form, Edit::Resolve);
            }
            let line = p.sequence;
            let mut notes = [0; 16];
            for s in 0..16 {
                let e = p.step(s, m);
                if let Some(b) = &e.bass
                    && b.rule == 11
                {
                    let dest = p.arrival().unwrap();
                    assert!((1..=2).contains(&(b.note.pitch - dest).abs()));
                    assert_eq!(line.bass >> s, 1);
                    arrive = Some(dest);
                    bass_links += 1;
                }
                if let Some(bass) = e.bass.filter(|b| b.rule == 18) {
                    let from = line.join_from - 1;
                    let note = p.manual.at(from).unwrap().top();
                    assert!(from < s && s - from <= 2 && s % 4 != 0);
                    assert_eq!((note.pitch - bass.note.pitch) % 12, 0);
                    assert!(note.pitch >= bass.note.pitch + 12 && p.next.is_none());
                    assert!(
                        note.seconds
                            > crate::rhythm::span(from, 2 * (s - from), 60. / m.bpm, p.swing)
                    );
                    unisons += 1;
                }
                if let Some(k) = e.keys {
                    let rank = k.ranks[0];
                    if rank.kind == crate::decision::Rule::Thread as u8 as f32 {
                        let pos = rank.borrowed as usize - 1;
                        let original = if pos >= 16 {
                            p.refrain.tail[pos - 16]
                        } else {
                            heard[pos]
                        };
                        assert_eq!(rank.original, f32::from(original));
                        assert_ne!(original, 0);
                        if rank.landing != 0. {
                            let before = line.bass & (((1u32 << (s + 1)) - 1) as u16);
                            let at = before
                                .checked_ilog2()
                                .unwrap_or_else(|| line.bass.trailing_zeros());
                            assert_eq!(rank.landing, p.low_line[at as usize].pitch as f32);
                        }
                        extended[p.upper().style as usize] += 1;
                    }
                    let note = k.notes.iter().flatten().map(|v| v.pitch).max().unwrap();
                    notes[s as usize] = note as u8;
                    if k.ranks[0].kind == crate::decision::Rule::Passing as u8 as f32 {
                        let rank = k.ranks[0];
                        let (from, to) = (rank.previous as i32, rank.goal as i32);
                        let before = notes[..s as usize]
                            .iter()
                            .copied()
                            .rfind(|&n| n != 0)
                            .unwrap();
                        let target = (s + 1..16).find_map(|s| p.manual.at(s)).unwrap();
                        assert_eq!(before as i32, from);
                        assert_eq!(
                            target.notes.iter().flatten().map(|v| v.pitch).max(),
                            Some(to)
                        );
                        assert!(
                            !s.is_multiple_of(4)
                                && (note - from).abs() <= 2
                                && (note - to).abs() <= 2
                        );
                        assert!((from - note) * (to - note) < 0);
                        passages += 1;
                    }
                }
            }
            if form == Edit::Write {
                heard = notes;
            }
            if p.refrain.source != 0 {
                assert_eq!(p.refrain.melody(), heard);
            }
            match form {
                Edit::Question => {
                    if let Some((at, n)) = p.refrain.postponed {
                        assert_eq!(p.current.style, Style::Deep);
                        assert_eq!(p.refrain.mask.count_ones(), 1);
                        assert_eq!(p.manual.attacks, p.refrain.mask);
                        assert_eq!(p.refrain.tail[at as usize], n);
                        assert_ne!(n, 0);
                        assert_eq!(p.refrain.omitted, 0);
                    } else {
                        let mask = 1 << (p.refrain.omitted - 1);
                        assert_eq!(p.manual.attacks, p.refrain.mask & !mask);
                        assert_ne!(p.refrain.mask & mask, 0);
                    }
                    question = Some(written.at);
                }
                Edit::Resolve => {
                    assert_eq!(question.take().unwrap() + 2, written.at);
                    assert_eq!(p.manual.attacks, 1 << (p.refrain.answer - 1));
                }
                Edit::Return | Edit::Variation | Edit::Restate => {
                    assert_eq!(p.manual.attacks, p.refrain.mask)
                }
                _ => {}
            }
            let r = line.reply;
            if r.source > 0 {
                assert_ne!(line.harmony & (1 << (r.source - 1)), 0);
                assert!(r.source < 16 && line.figure >> r.source != 0);
                replies += 1;
            }
        }
    }
    eprintln!(
        "arrangement edits {edits:?}, {bass_links} bass approaches, {passages} connections and {replies} replies"
    );
    eprintln!("{unisons} bass doublings, {extended:?} continuations of performed notes");
    assert!(unisons > 0 && extended.iter().all(|&n| n > 0));
    assert!(
        edits[1..].iter().all(|n| *n >= 100) && passages > 50 && bass_links > 250 && replies > 2000
    );
}

// Isolate the arrangement. Same tempo, key, form, entrance, three pitched
// sounds and kit. Compare the played attacks again after the first phrase.
#[test]
fn house_grooves_remain_distinct_on_one_set_of_instruments() {
    use std::collections::BTreeSet;
    let plan = Playlist {
        bars: 48,
        blend: 8,
        count: 1,
        route: 3,
    };
    let m = Mix {
        bpm: 124.,
        energy: 0.62,
        light: 0.58,
        variety: 0.67,
        ..Mix::default()
    };
    for variation in 0..4 {
        let mut drums: [BTreeSet<_>; 3] = Default::default();
        let mut voices: [BTreeSet<_>; 3] = Default::default();
        let mut swings = BTreeSet::new();
        let mut counts = [0; 4];
        for family in 0..4 {
            let mut p = Pulse::new(16903, 36, plan);
            let program = program::Program {
                rhythm: 4 * family + variation,
                tone: 2,
                motif: 5,
                form: 0,
                kit: 1,
            };
            p.current = Track::new(
                Style::House,
                36,
                &mut Random::new(84525),
                program,
                p.current.map,
            );
            p.current.voice = 0;
            p.current.low = 0;
            p.entrance = Entrance::Direct;
            swings.insert((1000. * p.current.swing).round() as i32);
            let mut tops: [Vec<_>; 3] = Default::default();
            let mut patterns: [Vec<_>; 3] = Default::default();
            for bar in 0..24 {
                p.start_bar(m, plan);
                let phrase = if bar < 4 {
                    0
                } else if bar < 16 {
                    1
                } else {
                    2
                };
                for s in 0..16 {
                    let e = p.step(s, m);
                    tops[phrase].push((
                        e.beats.kick.is_some(),
                        e.beats.clap.is_some(),
                        e.beats.hat.is_some(),
                    ));
                    patterns[phrase].push((e.bass.is_some(), e.keys.is_some()));
                    if e.keys.is_some() {
                        counts[family as usize] += 1;
                    }
                }
            }
            for (slot, grid) in drums.iter_mut().zip(tops) {
                slot.insert(grid);
            }
            for (slot, grid) in voices.iter_mut().zip(patterns) {
                slot.insert(grid);
            }
        }
        assert_eq!(drums.map(|d| d.len()), [4; 3]);
        assert_eq!(voices.map(|d| d.len()), [4; 3]);
        assert_eq!(swings.len(), 4);
        assert!(
            counts.iter().max().unwrap() - counts.iter().min().unwrap() >= 10,
            "{counts:?}"
        );
    }
}
// Follow actual top notes through three joins. A legal long gate must
// have at least one voice with enough recorded or generated sustain.
#[test]
fn one_singer_keeps_the_line_and_can_finish_its_syllables() {
    use crate::{
        circuit::{Hands, kit::kick},
        trace::{Output, Slot},
    };
    let mut long = [0; 4];
    let mut total = [0; 4];
    let mut together = [0; 4];
    let mut late = 0;
    let mut below = 0;
    let mut early = 0;
    let mut ties = 0;
    let mut joined = 0;
    let mut split = 0;
    let mut sync = 0;
    let mut short = 0;
    let mut worst = (0., 0, 0, 0, 0);
    for seed in 1..=96u32 {
        let playlist = Playlist {
            bars: 48,
            blend: [4, 8, 16][seed as usize % 3],
            count: 4,
            route: if seed % 2 == 0 { 228 } else { 27 },
        };
        let mut set = Pulse::new(seed * 65837, 33 + (seed % 12) as i32, playlist);
        let mut hands = Hands::default();
        let m = Mix {
            pulse: 1.,
            bpm: [96., 116., 126., 140.][seed as usize % 4],
            energy: 0.61,
            light: 0.54,
            variety: 0.70,
            ..Default::default()
        };
        let mut prior = None;
        for bar in 0..194 {
            set.start_bar(m, playlist);
            let tr = set.upper();
            let style = tr.style as usize;
            if let Some(next) = set.next {
                assert_ne!(next.subject.method, set.current.subject.method);
                assert_ne!(next.keyboard(), set.current.keyboard());
                assert_ne!(next.low_sound(), set.current.low_sound());
                assert_ne!(
                    kick(next.kit()).zone.index,
                    kick(set.current.kit()).zone.index
                );
            }
            let mut sung = [0; 2];
            let link = set.sequence.reply;
            let mut release = 0.;
            ties += u32::from(set.sequence.held > 0);
            for step in 0..16 {
                let mut slot = Slot::default();
                let score = set.step(step, m);
                let main = score.keys;
                Output {
                    cast: Default::default(),
                    live: None,
                    slot: &mut slot,
                }
                .pulse(score, &mut hands);
                let clock =
                    crate::rhythm::span(0, step * 2, 60. / m.bpm, set.swing) - slot.h.preroll;
                for layer in &slot.layers[..slot.h.voices as usize] {
                    // Include the pick/harp spread, the release of the actual
                    // sample and auxiliary stops in the second register.
                    let end = clock + layer.delay + layer.gate.min(layer.available);
                    if step + 1 == link.source && layer.row == 5. && layer.note == link.pitch as f32
                    {
                        release = end.max(release);
                    }
                    if layer.row == 6. {
                        assert_eq!(step, link.target);
                        assert!(release > clock + layer.delay);
                        late += usize::from(end > release + 0.0001);
                        below += usize::from(layer.sounding < (link.low + 7) as f32);
                        together[style] += 1;
                        if let Some(next) = (step + 1..16).find_map(|t| set.manual.at(t)) {
                            early += usize::from(
                                crate::harmony::distance(layer.sounding as i32, next.top().pitch)
                                    == 0,
                            );
                        }
                    }
                }
                let Some(group) = main else { continue };
                let note = group.top();
                assert_eq!(group.patch, tr.keyboard());
                assert!(set.chord.contains(note.pitch));
                if group.from > 0 {
                    assert_eq!(group.from, sung[0]);
                    assert!((1..=5).contains(&group.from.abs_diff(note.pitch)));
                    assert_eq!(slot.h.legato_from, group.from as f32);
                    joined += 1;
                }
                let rank = group.ranks[0];
                if rank.kind == 3. || rank.kind == 4. {
                    assert_eq!(rank.note(), note.pitch);
                    if let Some((patch, previous)) = prior
                        && patch == group.patch
                    {
                        assert_eq!(rank.previous, previous as f32);
                    }
                    assert!([5., 8.].contains(&rank.weight));
                }
                prior = Some((group.patch, note.pitch));
                sung = [note.pitch, sung[0]];
                if note.mark.units == 10 || note.mark.units == 14 {
                    split += 1;
                }
                if note.mark.across > 0 {
                    sync += 1;
                }
                let room = slot.layers[..slot.h.voices as usize]
                    .iter()
                    .filter(|x| x.row == 5. && x.note == note.pitch as f32)
                    .map(|x| x.available)
                    .fold(0., f32::max);
                assert!(room > 0.);
                if room + 0.002 < note.seconds {
                    short += 1;
                    if note.seconds - room > worst.0 {
                        worst = (
                            note.seconds - room,
                            seed,
                            bar,
                            note.pitch,
                            group.patch as u8,
                        );
                    }
                }
                total[style] += 1;
                long[style] += usize::from(note.seconds.min(room) > 0.40);
            }
        }
    }
    eprintln!(
        "Top attacks {total:?}, at least 400ms {long:?}, legato {joined}, odd gates {split}, sync {sync}, truncated {short}, worst {worst:?}"
    );
    for i in 0..4 {
        assert!(long[i] * 2 > total[i]);
    }
    assert!(joined > 250 && split > 100 && sync > 300);
    assert_eq!(short, 0);
    eprintln!(
        "Support layers {together:?}, late {late}, below {below}, early {early}, ties {ties}"
    );
    assert!(ties > 0 && together.iter().all(|&n| n > 0));
    assert_eq!((late, below, early), (0, 0, 0));
}

#[test]
fn chord_fingers_keep_the_melody_and_protect_another_hand() {
    use crate::harmony::{Spacing, bit};
    let c = Chord {
        bass: 36,
        guide: 39,
        support: 43,
        color: 46,
        mask: bit(36) | bit(38) | bit(39) | bit(43) | bit(46),
    };
    let pitches = |v: crate::trace::Voicing| [v.low, v.mid, v.high].map(|n| n as i32);
    // The low C is itself part of the chord. Choose a third and seventh
    // above it without replacing the original C or doubling the bass.
    let open = c.around(48, [0; 3], Spacing::default(), 36, 3);
    let [root, a, b] = pitches(open);
    assert_eq!(root, 48);
    assert_eq!(bit(a) | bit(b), bit(c.guide) | bit(c.color));
    assert_eq!(open.top, 48.);
    let answer = c.around(55, pitches(open), Spacing::default(), 36, 3);
    let next = pitches(answer);
    assert!([55, a, b].iter().all(|n| next.contains(n)));
    let mut room = Spacing::default();
    for p in 47..=73 {
        if p != 51 {
            room.exclude(p);
        }
    }
    let pair = c.around(55, pitches(open), room, 36, 3);
    assert_eq!(pitches(pair), [0, 51, 55]);
    room.reserve(51);
    assert_eq!(
        pitches(c.around(55, pitches(open), room, 36, 3)),
        [0, 0, 55]
    );
}

#[test]
fn each_cell_style_opens_real_chords_without_filling_the_whole_line() {
    use crate::harmony::distance;
    let m = Mix {
        pulse: 1.,
        bpm: 126.,
        energy: 0.61,
        light: 0.54,
        variety: 0.7,
        ..Default::default()
    };
    for route in 0..4 {
        let plan = Playlist {
            bars: 48,
            blend: 8,
            count: 1,
            route,
        };
        let mut shapes = std::collections::BTreeSet::new();
        let mut bare = 0;
        for seed in 1..=12 {
            let mut p = Pulse::new(65837 * seed, 36, plan);
            for _ in 0..48 {
                p.start_bar(m, plan);
                if p.next.is_some() {
                    assert!(p.sequence.accent.is_none());
                }
                for at in 0..16 {
                    let Some(written) = p.manual.at(at) else {
                        continue;
                    };
                    let actual = p.step(at, m).keys.unwrap();
                    let lead = actual.top();
                    assert_eq!(lead.pitch, written.top().pitch);
                    assert_eq!(lead.seconds, written.top().seconds);
                    let Some((_, selected)) = p.sequence.accent.filter(|(s, _)| *s == at) else {
                        if p.next.is_none() && actual.notes.iter().flatten().count() < 3 {
                            bare += 1;
                        }
                        continue;
                    };
                    let notes = actual.notes.map(|n| n.map_or(0, |n| n.pitch));
                    assert_eq!(
                        notes.map(|n| n as f32),
                        [selected.low, selected.mid, selected.high]
                    );
                    assert_ne!(p.sequence.tie, at + 1);
                    for (i, &n) in notes.iter().enumerate().filter(|(_, n)| **n > 0) {
                        assert!(p.chord.contains(n));
                        assert!(notes[i + 1..].iter().all(|&v| distance(n, v) >= 2));
                    }
                    if notes[0] != 0 {
                        shapes.insert([notes[1] - notes[0], notes[2] - notes[1]]);
                    }
                }
            }
        }
        assert!(shapes.len() >= 3 && bare > 0, "style {route}: {shapes:?}");
    }
}
