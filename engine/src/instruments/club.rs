//! The sequencer hands off four independent parts on one clock.
//! Only the performance rack mutates the sounding voices.
use super::Strike;
use crate::synth::Random;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patch {
    Clavi = 10,
    Drawbars,
    Wurlitzer,
    FmPiano,
    Pulse = 27,
    Round,
    Stab,
    Strings,
    Acid = 36,
    Cloud,
    Felt,
    Guitar,
    Mallet = 43,
    Harp,
    Clean,
    Grand,
    Pearl = 48,
    FeltPulse,
    Tenor,
    Harmon,
    Breath,
    RoundHorn,
    Brass,
    Choir,
}
pub const BOW: u8 = Patch::Choir as u8 + 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Low {
    Muted = 31,
    Hollow,
    Reed,
    Finger,
    Picked,
    Upright = 40,
    Sub,
    Square,
}
pub struct Bass {
    pub rule: u8,
    pub note: Strike,
    pub sound: Low,
}

pub struct Kit {
    pub ground: crate::development::Ground,
    pub keys_ground: crate::development::Ground,
    pub figure_ground: crate::development::Ground,
    pub skin: Option<f32>,
    pub kick: u8,
    pub soften: f32,
    pub bass_damping: f32,
    pub tuning: i32,
    pub top: [(u8, crate::development::Ground); 2],
    pub blend: f32,
    pub depth: f32,
    pub tone: u8,
    pub companion: u8,
}

pub enum Detail {
    Pickup(f32),
    Tap(f32),
}

#[derive(Default)]
pub struct Hits {
    pub kick: Option<f32>,
    pub hat: Option<(f32, bool)>,
    pub aperture: f32,
    pub clap: Option<(f32, f32)>,
    pub detail: Option<Detail>,
    pub palm: bool,
}

#[derive(Clone, Copy)]
pub struct Keyboard {
    pub from: i32,
    pub ranks: [crate::trace::Rank; 2],
    pub patch: Patch,
    pub notes: [Option<Strike>; 3],
}
impl Keyboard {
    // Only strings crossed by this stroke take time. A single pluck
    // starts on its subdivision in every octave, as does the lowest
    // finger of a chord, regardless of the order of the array.
    pub fn spread(&self, key: i32) -> f32 {
        let crossing = match self.patch {
            Patch::Harp => 0.0035,
            Patch::Clean => 0.0028,
            Patch::Guitar => 0.0022,
            _ => return 0.,
        };
        crossing
            * self
                .notes
                .iter()
                .flatten()
                .filter(|n| n.pitch < key)
                .count() as f32
    }
    pub fn top(&self) -> Strike {
        self.notes
            .iter()
            .flatten()
            .copied()
            .max_by_key(|n| n.pitch)
            .unwrap()
    }
    pub fn with_choice(mut self, rank: crate::trace::Rank) -> Self {
        self.ranks[0] = rank;
        self
    }
    pub fn single(patch: Patch, note: Strike) -> Self {
        Self {
            from: 0,
            patch,
            notes: [Some(note), None, None],
            ranks: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Timing {
    pub lead: f32,
    pub delay: [f32; 7],
}
pub struct ClubStep {
    pub light: f32,
    pub timing: Timing,
    pub kit: Option<Kit>,
    pub sweep: f32,
    pub drum_seed: u32,
    pub beats: Hits,
    pub bass: Option<Bass>,
    pub keys: Option<Keyboard>,
    pub bow: [Option<Strike>; 2],
    pub comping: [Option<Strike>; 4],
    pub figure: Option<Keyboard>,
    pub colour: Random,
}

impl ClubStep {
    // A read-only representation of this exact performance for the guide.
    pub fn attacks(&self) -> u32 {
        let played = [
            self.beats.kick.is_some(),
            self.beats.clap.is_some(),
            self.beats.hat.is_some(),
            self.beats.hat.is_some_and(|(_, open)| open),
            self.beats.detail.is_some(),
            self.bass.is_some(),
            self.keys.is_some(),
            self.figure.is_some(),
        ];
        // Bits 8..10 carry deck ownership.
        let sustained = u32::from(self.bow[0].is_some() || self.comping[0].is_some()) << 11;
        played
            .into_iter()
            .enumerate()
            .fold(sustained, |mask, (i, yes)| mask | ((yes as u32) << i))
    }
}

#[test]
fn only_a_real_chord_has_string_crossings() {
    let note = |p| Strike::held(p, 0.02, 0.3, 0.6);
    for patch in [Patch::Guitar, Patch::Clean, Patch::Harp] {
        let mut chord = Keyboard::single(patch, note(76));
        assert_eq!(chord.spread(76), 0.);
        chord.notes = [Some(note(76)), Some(note(52)), Some(note(60))];
        assert_eq!(chord.spread(52), 0.);
        assert!(chord.spread(60) > 0.);
        assert_eq!(chord.spread(76), 2. * chord.spread(60));
        assert!(chord.spread(76) <= 0.007);
    }
}
