//! An isolated demonstration for a player who is not in the current
//! arrangement. Never touch the composer's clocks or the main musicians.
use crate::{
    acoustic::Touch,
    harmony::{Chord, in_register},
    stage::{PLAYERS, Part, Tracks, flag},
    synth::{Bank, Colour, Note, Wave},
};

pub struct Preview {
    bank: Box<Bank>,
    level: [f32; PLAYERS],
    pub selected: Option<Part>,
    playing: Option<Part>,
    time: u32,
    note: usize,
    fade: f32,
    speed: f32,
}
impl Preview {
    pub fn new(w: &Wave, seed: u32) -> Self {
        Self {
            bank: Box::new(Bank::small(seed ^ 0x35abe88, w)),
            selected: None,
            level: [0.; PLAYERS],
            playing: None,
            time: 0,
            note: 0,
            fade: 0.,
            speed: 1. / (0.052 * w.rate),
        }
    }
    pub fn active(&self) -> bool {
        self.playing.is_some()
    }
    pub fn prepare(&mut self, touch: [Touch; PLAYERS], levels: [f32; 9]) {
        let [pluck, wood, bass, keys, bow, _, _, kit, wind] = levels;
        self.level = [bass, kit, pluck, keys, wood, bow, wind];
        self.bank.touch = touch;
        if self.playing.is_some() {
            self.bank.prune();
        }
    }
    pub fn guest(&self, group: u8) -> Option<Part> {
        self.selected
            .filter(|p| !matches!(p, Part::Bass | Part::Kit | Part::Mist) && group & flag(*p) == 0)
    }
    fn strike(&mut self, p: Part, chord: Chord, w: &Wave) {
        // A small instrumental study from the current chord. These
        // notes do not replace any notes in the main performance.
        let (colour, register, rise, life, gain, period) = match p {
            Part::Pluck => (Colour::String, 55, 0.009, 0.56, 0.052, 0.59),
            Part::Wood => (Colour::Harp, 54, 0.027, 1.05, 0.028, 0.89),
            Part::Keys => (Colour::Grand, 50, 0.014, 1.16, 0.032, 0.92),
            Part::Bow => (
                if self.note % 6 < 3 {
                    Colour::Felt
                } else {
                    Colour::Air
                },
                48,
                0.26,
                0.95,
                0.039,
                1.73,
            ),
            Part::Wind => (Colour::Pipe, 57, 0.105, 0.70, 0.031, 1.07),
            _ => unreachable!(),
        };
        let i = self.note % 6;
        let root = in_register(chord.bass, register);
        let guide = in_register(chord.guide, register + 3);
        let upper = in_register(chord.support, register + 5);
        let midi = [root, guide, upper, guide, upper, root][i];
        let velocity = [0.57, 0.38, 0.75, 0.48, 0.55, 0.41][i];
        self.bank.play(
            Note {
                gate: None,
                colour,
                midi,
                rise,
                fall: life,
                pan: 0.,
                gain: gain * (0.68 + 0.51 * velocity),
                tone: 0.52,
                velocity,
                delay: 0.,
            },
            w,
            Default::default(),
        );
        self.time = (w.rate * period * if i == 5 { 2. } else { 1. }) as u32;
        self.note += 1;
    }
    #[inline]
    pub fn mix(&mut self, group: u8, chord: Chord, w: &Wave, tracks: &mut Tracks) {
        let guest = self.guest(group);
        if guest.is_none() && self.playing.is_none() {
            return;
        }
        if self.playing != guest && self.fade == 0. {
            self.bank.retain(0, 0.006, w);
            self.playing = guest;
            self.note = 0;
            self.time = 0;
        }
        let Some(p) = self.playing else {
            return;
        };
        let adding = self.playing == guest;
        if adding {
            if self.time == 0 {
                self.strike(p, chord, w);
            }
            self.time -= 1;
            self.fade = (self.fade + self.speed).min(1.);
        } else {
            self.fade = (self.fade - self.speed).max(0.);
        }
        let voices = self.bank.tick(w, 0.08, 1., 1.);
        let (wire, bar, keys, _) = self.bank.acoustic.tick();
        let signal = match p {
            Part::Pluck => wire,
            Part::Wood => bar,
            Part::Keys => keys,
            _ => voices[p as usize],
        };
        let q = self.fade * self.fade * (3. - 2. * self.fade);
        for (y, x) in tracks[p as usize].iter_mut().zip(signal) {
            *y += q * (x * self.level[p as usize] - *y);
        }
    }
}
