//! The melody as played, after voicing, gate fitting and rubato. Music
//! decisions use the upper voice. Register reservations include all fingers.
use crate::{
    harmony::Spacing,
    instruments::{Strike, club::Keyboard},
    rhythm::{Gate, gap, span},
    synth::Note,
};

pub trait Voices: Copy {
    fn visit(&self, take: impl FnMut(i32, Gate));
}
impl Voices for Strike {
    fn visit(&self, mut take: impl FnMut(i32, Gate)) {
        take(
            self.pitch,
            Gate {
                note: self.mark,
                seconds: self.seconds,
            },
        );
    }
}
impl Voices for Keyboard {
    fn visit(&self, mut take: impl FnMut(i32, Gate)) {
        for note in self.notes.iter().flatten() {
            note.visit(&mut take);
        }
    }
}
impl Voices for Note {
    fn visit(&self, mut take: impl FnMut(i32, Gate)) {
        take(self.midi, self.gate.expect("a melodic note needs a gate"));
    }
}

/// A zero pitch denotes the silence before the first attack. The remaining
/// seconds are measured from the grid position, including onset delay.
#[derive(Clone, Copy, Default, Debug)]
pub struct Head {
    pub at: u8,
    pub pitch: i32,
    pub motion: i32,
    pub across: u8,
    pub delay: f32,
    pub left: f32,
    pub carried: bool,
}

#[derive(Clone)]
pub struct Lane<T> {
    notes: [Option<T>; 16],
    pub attacks: u16,
    spacing: [Spacing; 32],
    heads: [Head; 16],
    before: Head,
    pub beat: f32,
    pub swing: f32,
}
impl<T: Copy> Default for Lane<T> {
    fn default() -> Self {
        Self {
            notes: [None; 16],
            attacks: 0,
            spacing: Default::default(),
            heads: Default::default(),
            before: Head::default(),
            beat: 0.,
            swing: 0.,
        }
    }
}
impl<T: Copy> Lane<T> {
    pub fn advance(&mut self, beat: f32, swing: f32) {
        // A tail may carry or prompt an answer for one bar. An entire
        // written rest ends the conversation, even on an unchanged chord.
        self.before = if self.attacks != 0 {
            let mut last = self.heard(16);
            last.carried = true;
            last.delay = 0.;
            last
        } else {
            Head::default()
        };
        self.beat = beat;
        self.swing = swing;
        self.notes.fill(None);
        self.attacks = 0;
        self.spacing.copy_within(16.., 0);
        self.spacing[16..].fill(Spacing::default());
    }
    pub fn at(&self, step: u8) -> Option<T> {
        self.notes[step as usize]
    }
    pub fn head(&self, step: u8) -> Head {
        debug_assert!(self.at(step).is_some());
        self.heads[step as usize]
    }
    /// Last attack strictly before this position. A future pitch may keep
    /// its space but can never be the source of a response.
    pub fn heard(&self, step: u8) -> Head {
        let mask = (self.attacks as u32) & ((1u32 << step) - 1);
        let (mut lead, start) = if let Some(i) = mask.checked_ilog2() {
            (self.head(i as u8), i as u8)
        } else {
            (self.before, 0)
        };
        lead.left -= span(start, (step - start) * 2, self.beat, self.swing);
        lead
    }
    pub fn next(&self, step: u8) -> (u8, i32) {
        let end = step + gap(self.attacks, step);
        (end, if end < 16 { self.head(end).pitch } else { 0 })
    }
    pub fn write(&mut self, step: u8, event: T, delay: f32)
    where
        T: Voices,
    {
        self.place(step, event, delay, false)
    }
    pub fn write_across(&mut self, step: u8, event: T, delay: f32)
    where
        T: Voices,
    {
        self.place(step, event, delay, true)
    }
    /// End of the reservation, in sixteenths, including the release.
    /// The previous bar can use the same bound before picking its last pitch.
    pub fn reserve_until(beat: f32, step: u8, time: f32) -> usize {
        (step as usize + (4. * (time + 0.058) / beat + 0.23).ceil() as usize).min(32)
    }

    fn place(&mut self, step: u8, event: T, delay: f32, across: bool)
    where
        T: Voices,
    {
        debug_assert!(self.beat > 0. && (self.attacks >> step) == 0);
        let prev = self.heard(step).pitch;
        let mut lead = Head::default();
        event.visit(|pitch, gate| {
            let left = gate.seconds + delay;
            if pitch > lead.pitch {
                lead = Head {
                    at: step,
                    pitch,
                    motion: if prev == 0 { 0 } else { pitch - prev },
                    across: gate.note.across,
                    left,
                    delay,
                    carried: false,
                };
            }
            // Conservative reserve for swing, spread and the release. The
            // permission to play *under* a note uses its shorter exact gate.
            let last = Self::reserve_until(self.beat, step, left);
            for guard in &mut self.spacing[step as usize..last] {
                guard.reserve(pitch);
                if across {
                    guard.avoid_neighbours(pitch);
                }
            }
        });
        debug_assert!(lead.pitch != 0);
        self.notes[step as usize] = Some(event);
        self.heads[step as usize] = lead;
        self.attacks |= 1 << step;
    }
    pub fn occupied(&self, step: u8, count: usize) -> Spacing {
        let mut window = Spacing::default();
        let i = step as usize;
        for &slot in &self.spacing[i..(i + count).min(self.spacing.len())] {
            window.union(slot);
        }
        window
    }
}

/// The optional hand gets its pitches only after the lead has reserved
/// its gates. Freeze the small, resolved bar for the player and inspector.
/// Empty candidates are real rests, never phantom attacks on the grid.
#[derive(Clone)]
pub struct Counterline<T, const N: usize> {
    pub attacks: u16,
    pub rests: u16,
    events: [Option<T>; N],
}
impl<T: Copy, const N: usize> Default for Counterline<T, N> {
    fn default() -> Self {
        Self {
            attacks: 0,
            rests: 0,
            events: [None; N],
        }
    }
}
impl<T: Copy, const N: usize> Counterline<T, N> {
    pub fn write(mut mask: u16, mut score: impl FnMut(u8) -> Option<T>) -> Self {
        debug_assert!(mask.count_ones() as usize <= N);
        let mut bar = Self::default();
        while mask != 0 {
            let bit = mask.isolate_lowest_one();
            let step = bit.trailing_zeros() as u8;
            mask &= mask - 1;
            if let Some(note) = score(step) {
                let slot = bar.attacks.count_ones() as usize;
                bar.events[slot] = Some(note);
                bar.attacks |= bit;
            } else {
                bar.rests |= bit
            }
        }
        bar
    }
    pub fn at(&self, s: u8) -> Option<T> {
        let bit = 1 << s;
        if self.attacks & bit == 0 {
            return None;
        }
        self.events[(self.attacks & (bit - 1)).count_ones() as usize]
    }
}
#[test]
fn one_reserved_slot_does_not_move_the_remaining_events() {
    let line = Counterline::<_, 3>::write(0x0209, |s| (s != 3).then_some(s));
    assert_eq!(line.attacks, 0x0201);
    assert_eq!(line.rests, 8);
    assert_eq!(line.at(3), None);
    assert_eq!(line.at(9), Some(9));
}
#[test]
fn a_late_attack_keeps_its_register_during_the_release_across_a_bar() {
    let mut lane = Lane::default();
    let n = Strike::held(61, 0.2, 0.099, 0.8);
    lane.advance(0.54, 0.);
    lane.write(15, n, 0.);
    lane.advance(0.54, 0.);
    let overlap = lane.occupied(0, 1);
    for note in [60, 61, 62] {
        assert!(!overlap.clear(note))
    }
    for note in [49, 59, 63, 73] {
        assert!(overlap.clear(note))
    }
    assert!(lane.occupied(1, 1).clear(61));
    assert_eq!(lane.attacks, 0);
}
