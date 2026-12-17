//! Native instrumentation of the same inner loop used by the worklet.
//! Only the current test thread is metered. Launch, assertion formatting,
//! the test harness and tests running on other threads are excluded.
use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Meter;
thread_local! {
    static COUNTER:Cell<Option<u64>>=const{Cell::new(None)};
}
fn record() {
    let _ = COUNTER.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1))
        }
    });
}
// SAFETY: System receives the original layout, address and size unchanged.
// Counting uses a const-initialised, drop-free cell without any heap storage.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record();
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, n: usize) -> *mut u8 {
        record();
        unsafe { System.realloc(ptr, layout, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn profile(mode: usize) -> Tone {
    let mut p = [0.; CONTROLS];
    p[..20].copy_from_slice(&[
        mode as f32,
        [65., 47., 120., 50.][mode],
        0.8,
        0.54,
        0.65,
        0.59,
        0.51,
        0.78,
        0.76,
        0.73,
        0.87,
        0.72,
        0.84,
        0.86,
        0.62,
        0.91,
        0.81,
        0.83,
        0.8,
        0.,
    ]);
    p[ARRANGEMENT..].copy_from_slice(&[
        32.,
        8.,
        4.,
        228.,
        0.,
        match mode {
            2 => 15.,
            3 => 45.,
            _ => 127.,
        },
    ]);
    Tone::read(&p)
}
#[test]
fn edits_transitions_and_render_do_not_visit_the_heap() {
    let mut e = Engine::new(48000., 1927345, profile(0));
    let mut total = 0.;
    COUNTER.with(|v| v.set(Some(0)));
    for k in 0..(375 * 190) {
        match k {
            1800 => e.preview.selected = Some(Part::Wind),
            2680 => e.preview.selected = None,
            3000 => e.room.listen(true, false),
            4077 => e.room.listen(false, false),
            6100 => e.set(profile(1)),
            11110 => e.set(profile(3)),
            15491 => e.score.vary(83313),
            19254 => e.set(profile(0)),
            21604 => e.set(profile(2)),
            22100 => e.meter.enabled = true,
            51512 => e.set(profile(3)),
            61300 => e.score.vary(228412),
            69200 => e.set(profile(1)),
            _ => {}
        }
        e.trace.watch(k > 500 && k < 69999);
        e.render(BLOCK);
        if e.trace.watching && e.score.event != 0 {
            e.trace.project(
                &e.score,
                trace::Forecast::new(e.sound, e.target, e.elapsed, e.since_change, e.wave.rate),
            );
        }
        if e.meter.enabled && k % 6 == 0 {
            e.meter.finish(e.wave.rate);
        }
        total += e.out[25].abs();
    }
    let visits = COUNTER.with(|v| v.take());
    assert_eq!(visits, Some(0));
    assert!(total.is_finite() && total > 0.);
}

#[test]
fn equal_costs_keep_the_first_legal_note_and_record_the_blocked_one() {
    use crate::{
        decision::Rule,
        harmony::{Chord, Spacing, bit},
        trace::Rank,
    };
    // C3 and D3 tie for a target C-sharp. E-flat in the neighbouring
    // voice makes D3 unavailable, even if the next target is D3 itself.
    let c = Chord {
        bass: 36,
        guide: 39,
        support: 43,
        color: 46,
        mask: bit(48) | bit(50),
    };
    let select = |target, space| {
        Rank::search(Rule::Figure, 47..=53, target, 0)
            .select(c, space, |note| (note - target).abs())
    };
    let tied = select(49, Spacing::default());
    assert_eq!(
        (tied.note(), tied.count, tied.other, tied.price, tied.cost),
        (48, 2., 50., 1., 1.)
    );
    let mut occupied = Spacing::default();
    occupied.add(51);
    let blocked = select(50, occupied);
    assert_eq!((blocked.note(), blocked.count, blocked.price), (48, 1., 2.));
    assert_eq!(
        (blocked.blocks, blocked.excluded, blocked.block_cost),
        (1., 50., 0.)
    );
}

#[test]
fn forecast_has_the_same_sections_and_voices_across_all_deck_handoffs() {
    use crate::trace::Forecast;
    let mut sound = profile(2);
    let mut methods = [false; 6];
    for seed in 1..=10 {
        sound.plan.route = if seed % 2 == 0 { 27 } else { 228 };
        sound.plan.blend = [4, 8, 16][seed as usize % 3];
        let mut score = Score::new(seed * 37519, sound.plan);
        score.enabled = sound.enabled;
        let mut step = vec![trace::Slot::default(); 32];
        let mut tape = trace::Recorder::new();
        let w = Wave::new(48000.);
        let mut ensemble = Ensemble::new(seed, &w);
        // Advance on the same non-rendering output as the inspector.
        score.tick(sound.mix, Some(&mut ensemble), &w, &mut tape, 0);
        let clock = Forecast::new(sound, sound, 0., 0., 48000.);
        score.project(clock, &mut step);
        for s in &step {
            if s.h.step == 0. {
                assert_eq!(s.sequence[(s.h.phrase as usize) / 2].root, s.h.root);
            }
            for rank in s.choices.iter().filter(|x| x.count > 0.) {
                assert!(
                    s.notes
                        .iter()
                        .any(|n| n.row == rank.row && n.note == rank.pitch)
                );
            }
        }
        // The musical cursor can cross complete blends without instantiating audio voices.
        let mut span = vec![trace::Slot::default(); 16 * 32 * 5];
        score.project(Forecast::new(sound, sound, 0., 0., 48000.), &mut span);
        for s in &span {
            if s.h.overlap > 0. {
                methods[s.h.junction as usize] = true;
                for (bit, at) in [s.h.bass_at, s.h.harmony_at, s.h.figure_at]
                    .into_iter()
                    .enumerate()
                {
                    assert_eq!(s.h.owners as u8 & (1 << bit) != 0, s.h.overlap > at);
                }
            }
            assert!(s.h.rejected == 0. && s.h.voices <= 18. && s.h.events <= 10.);
            for source in s.layers.iter().take(s.h.voices as usize) {
                assert!(
                    s.notes
                        .iter()
                        .any(|n| n.row == source.row && n.note == source.note)
                );
            }
        }
        for (a, b) in step.iter().zip(&span) {
            assert_eq!(a.h, b.h);
            assert_eq!(a.notes, b.notes);
            assert_eq!(a.layers, b.layers);
        }
    }
    assert!(methods.into_iter().all(|seen| seen));
}

#[test]
fn a_slow_tempo_curve_accumulates_sub_ulp_steps_instead_of_sticking() {
    let dt = BLOCK as f32 / 48000.;
    for (mode, bpm) in [(0, 60.), (1, 49.), (2, 126.), (3, 50.)] {
        let mut target = profile(mode);
        target.mix.bpm = bpm;
        let mut a = target;
        let mut expected = f64::from(bpm);
        let k = f64::from(1. - (-dt / Tone::GLIDE).exp());
        for frame in 1..=375 * 90 {
            let next = target.at(frame as f64 * f64::from(dt));
            a.glide(next, dt);
            expected += (f64::from(next.mix.bpm) - expected) * k;
            let error = (f64::from(a.mix.bpm) - expected).abs();
            assert!(
                error < 0.00001,
                "mode {mode}, frame {frame}, BPM error {error}"
            );
        }
    }
}
