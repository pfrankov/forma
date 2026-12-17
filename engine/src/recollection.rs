//! One audible call per acoustic cycle. Only pitches, positions and
//! touch are kept. All accompaniment and gates are written anew.
use crate::{
    decision::Rule,
    harmony::Chord,
    phrase::Gesture,
    trace::{Rank, Slot},
};
#[derive(Clone, Copy, Debug, Default)]
struct Touch {
    key: u8,
    onset: u8,
    units: u8,
    force: f32,
    reply: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Recollection {
    bar: u8,
    calls: [Touch; 3],
}
impl Recollection {
    pub fn listen(&mut self, at: u8, sleeping: bool, line: [Gesture; 5]) {
        if self.bar != 0
            || at >= 16
            || line[0].pitch == 0
            // The second half of an opening may be the first audible
            // fragment after a prelude. Remember the complete call at
            // the next four-bar head. Sleep keeps its single tone.
            || (!sleeping && at < 12 && (!at.is_multiple_of(4) || line[1].pitch == 0))
        {
            return;
        }
        self.bar = at + 1;
        for (v, g) in self.calls.iter_mut().zip(line) {
            *v = Touch {
                key: g.pitch as u8,
                onset: g.when,
                units: g.value.units,
                force: g.strength,
                reply: g.reply,
            };
        }
    }
    pub fn describe(&self, out: &mut Slot, step: u8, at: u8, quoted: bool) {
        if self.bar == 0 {
            return;
        }
        let mut line = [0; 16];
        if step == 0 {
            for n in self.calls {
                if n.key > 0 {
                    line[n.onset as usize] = n.key;
                }
            }
        }
        let edit = if quoted {
            4
        } else if self.bar == at + 1 {
            1
        } else {
            0
        };
        out.theme(step, self.bar, edit, line);
    }
    pub fn first(&self) -> i32 {
        i32::from(self.calls[0].key)
    }
    // Keep the breathing room of a sleeping line. Only return its
    // original pitch when it belongs to a chord with an existing onset.
    pub fn quote(&self, c: Chord, sleeping: bool, notes: &mut [Gesture; 5]) -> Option<usize> {
        if self.bar == 0 || notes[0].pitch == 0 {
            return None;
        }
        if sleeping {
            let pitch = i32::from(self.calls[0].key);
            if !c.contains(pitch) {
                return None;
            }
            notes[0].pitch = pitch;
            notes[0].strength *= 0.91;
            notes[0].decision = Rank::search(Rule::Recall, 53..=72, pitch, pitch).select(
                c,
                Default::default(),
                |n| 5 * (n - pitch).abs(),
            );
            return Some(1);
        }
        notes.fill(Gesture::default());
        let mut len = 0;
        for (dest, source) in notes.iter_mut().zip(self.calls) {
            if source.key == 0 {
                break;
            }
            // These are goals. The writer fits them as one line below.
            dest.pitch = i32::from(source.key);
            dest.when = source.onset;
            dest.strength = source.force * 0.89;
            dest.value.units = source.units;
            dest.reply = source.reply;
            len += 1;
        }
        Some(len)
    }
}
