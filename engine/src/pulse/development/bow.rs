//! A sustained colour under a moving line. Pick the interval after both
//! gestures have their actual gates, never from an independent progression.
use super::{Pulse, Strike};
use crate::{
    rhythm::{Art, Value},
    trace::Voicing,
};

#[derive(Clone, Copy, Default)]
pub(in crate::pulse) struct Bow {
    pub at: u16,
    pub notes: [Option<Strike>; 2],
    pub grip: Voicing,
}

impl Pulse {
    pub(super) fn sustain(&mut self, pitch: Option<i32>, colour: f32) {
        let prior = self.lines.bow.grip;
        self.lines.bow = Bow::default();
        let Some(pitch) = pitch else {
            return;
        };
        // One sustained partial of the repeated note. A missing entry is
        // silence, never a cue to pick another note or another onset.
        let step = 3;
        let mut room = self.manual.occupied(0, 16);
        room.union(self.lines.other.occupied(0, 16));
        room.union(self.lines.bass_window(0, 16));
        if !room.clear(pitch) || !self.chord.contains(pitch) {
            return;
        }
        let mut grip = Voicing::from_previous([prior.low as i32, 0, 0]);
        grip.offer([pitch, 0, 0], 0);
        let mark = Value::new((32 - step) * 2, Art::Line);
        let seconds = mark.play(step, self.manual.beat, self.swing, 0.96).seconds;
        let note = Strike {
            pitch,
            pan: -0.71,
            velocity: 0.68,
            colour,
            level: 0.019 + 0.014 * colour,
            seconds,
            mark,
        };
        self.lines.bow = Bow {
            at: 1 << step,
            notes: [Some(note), None],
            grip,
        };
    }
}
