//! Controlled listening tests. Change one performer and assert that the
//! same score reaches the mixer each time. No audio devices or GUI.
use super::*;
use std::{env, fs, io::Write, path::PathBuf};

#[test]
#[ignore = "file render, see scripts/audition.mjs"]
fn same_score_with_other_instruments() {
    let path = PathBuf::from(env::var_os("FORMA_AUDITION").unwrap());
    for line in fs::read_to_string(path.join("list.txt")).unwrap().lines() {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap();
        assert!(name.chars().all(|v| v.is_ascii_alphanumeric() || v == '-'));
        let seed = words.next().unwrap().parse::<u32>().unwrap();
        let row = words.next().unwrap().parse::<usize>().unwrap();
        let seconds = words.next().unwrap().parse::<usize>().unwrap();
        assert!(row < 8 && (2..=60).contains(&seconds));
        let values: Vec<f32> = fs::read_to_string(path.join(format!("{name}.settings")))
            .unwrap()
            .split_whitespace()
            .map(|v| v.parse::<f32>().unwrap())
            .collect();
        let settings = Tone::read(values.as_slice().try_into().unwrap());
        let mut reference = None;
        let mut n = 0;
        for id in words.take(6) {
            let id = id.parse::<u16>().unwrap();
            let mut player = Engine::new(48000., seed, settings);
            player.score.casting.audition = Some((row, id));
            let mut saved = Vec::new();
            let mut active = 0;
            let mut f = std::io::BufWriter::new(
                fs::File::create(path.join(format!("{name}-{id}.raw"))).unwrap(),
            );
            let mut log = std::io::BufWriter::new(
                fs::File::create(path.join(format!("{name}-{id}.tsv"))).unwrap(),
            );
            writeln!(
                log,
                "time\tbar\tstep\trow\tinstrument\tpitch\tseconds\tdelay\tvoice\tlevel"
            )
            .unwrap();
            let mut peak = 0f32;
            for _ in 0..seconds * 48000 / BLOCK {
                player.render(BLOCK);
                if player.score.event != 0 {
                    let frame = &player.trace.rows[player.trace.pos];
                    assert_eq!(frame.h.rejected, 0.);
                    for note in &frame.notes[..frame.h.events as usize] {
                        writeln!(
                            log,
                            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            frame.h.elapsed,
                            frame.h.bar,
                            frame.h.step,
                            note.row,
                            note.instrument,
                            note.note,
                            note.seconds,
                            note.delay,
                            note.voice,
                            note.level
                        )
                        .unwrap();
                        saved.push((
                            frame.h.bar,
                            frame.h.step,
                            note.row,
                            note.instrument,
                            note.note,
                            note.units,
                            note.seconds,
                            note.art,
                            note.delay,
                        ));
                        active += usize::from(note.row as usize == row);
                    }
                }
                for i in 0..BLOCK {
                    for v in [player.out[i], player.out[i + BLOCK]] {
                        assert!(v.is_finite());
                        peak = peak.max(v.abs());
                        f.write_all(&v.to_le_bytes()).unwrap();
                    }
                }
            }
            log.flush().unwrap();
            f.flush().unwrap();
            assert!(peak > 0.001 && peak <= 1.);
            assert!(active > 0, "no played notes in the selected row for {name}");
            println!(
                "{name} {id}: {active} notes of {}, peak {peak:.4}",
                saved.len()
            );
            if let Some(old) = &reference {
                assert_eq!(&saved, old)
            } else {
                reference = Some(saved)
            }
            n += 1;
        }
        assert!((2..=6).contains(&n));
    }
}
