//! The musical material of a record, independent of the session number,
//! output speed and instrument settings. These are the composer's chosen
//! intervals, harmonic supports and attack positions, never PCM or a
//! forecast of performed events.
use crate::harmony::Chord;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Material(pub [f32; 5]);

impl Material {
    pub fn new(notes: [u8; 6], support: [u8; 4], rhythm: [u16; 2]) -> Self {
        // These integers fit exactly in the worklet's f32 meter. Group
        // three MIDI notes or four chord descriptions per field.
        let triple =
            |s: &[u8]| (u32::from(s[0]) | (u32::from(s[1]) << 7) | (u32::from(s[2]) << 14)) as f32;
        let changes = support
            .iter()
            .rev()
            .fold(0_u32, |a, &b| a * 64 + u32::from(b));
        Self([
            triple(&notes[..3]),
            triple(&notes[3..]),
            changes as f32,
            rhythm[0] as f32,
            rhythm[1] as f32,
        ])
    }

    pub fn support(chord: Chord) -> u8 {
        Self::harmony(chord.bass, chord.mask)
    }

    pub fn harmony(bass: i32, mask: u16) -> u8 {
        use crate::harmony::bit;
        let third = if mask & bit(bass + 3) != 0 {
            1
        } else if mask & bit(bass + 4) != 0 {
            2
        } else {
            3
        };
        bass.rem_euclid(12) as u8 | third << 4
    }
}

// Read the first six pitches and the first two occupied measures of
// a committed passage. Empty steps remain part of the rhythmic spacing.
#[derive(Default)]
pub(crate) struct Opening {
    notes: [u8; 6],
    used: usize,
    hands: [u16; 2],
    bars: usize,
}
impl Opening {
    pub fn measure(&mut self, line: impl Iterator<Item = (u8, i32)>) {
        let mut mask = 0u16;
        for (step, pitch) in line {
            if pitch == 0 {
                continue;
            }
            mask |= 1 << step;
            if self.used < 6 {
                self.notes[self.used] = pitch as u8;
                self.used += 1;
            }
        }
        if mask != 0 && self.bars < 2 {
            self.hands[self.bars] = mask;
            self.bars += 1;
        }
    }
    pub fn finish(self, support: [u8; 4]) -> Material {
        Material::new(self.notes, support, self.hands)
    }
}

#[test]
fn rests_leave_holes_and_the_five_meter_fields_round_trip() {
    let mut head = Opening::default();
    head.measure(std::iter::empty());
    head.measure([(0, 0), (1, 55), (5, 57), (15, 60)].into_iter());
    head.measure([(1, 62), (3, 67)].into_iter());
    head.measure([(0, 64), (9, 59)].into_iter());
    let supports = [16, 35, 52, 59];
    let [first, second, harmony, left, right] = head.finish(supports).0.map(|n| n as u32);
    assert_eq!(first, 55 | (57 << 7) | (60 << 14));
    assert_eq!(second, 62 | (67 << 7) | (64 << 14));
    assert_eq!(harmony, 16 | (35 << 6) | (52 << 12) | (59 << 18));
    assert_eq!([left, right], [0x8022, 0xa]);
}
