//! Musical events cross this boundary once per score step. The render
//! path only advances already allocated instruments and their tails.
mod analogue;
pub mod club;
mod figures;
mod strings;
use crate::{
    acoustic::Touch,
    harmony::Chord,
    score::Mix,
    stage::{PLAYERS, Part, Tracks},
    synth::{Bank, Wave},
};
use analogue::Analogue;
use figures::Figures;
pub use figures::Sound;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub mark: crate::rhythm::Value,
    pub pitch: i32,
    pub level: f32,
    pub velocity: f32,
    pub seconds: f32,
    pub colour: f32,
    pub pan: f32,
}

impl Strike {
    pub fn held(pitch: i32, level: f32, seconds: f32, pressure: f32) -> Self {
        Self {
            mark: Default::default(),
            pitch,
            level,
            seconds,
            velocity: pressure,
            colour: pressure,
            pan: 0.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Chord,
    Hold { lane: usize, from: i32 },
    Resolve(usize),
}
#[derive(Clone, Copy)]
pub struct Voicing {
    pub change: Change,
    /// One-based index into the preceding chord, in sounding register.
    pub ties: [u8; 3],
    pub chord: Chord,
    pub bass: Strike,
    pub upper: [Strike; 3],
    pub bloom: [f32; 3],
    /// Individual pressure peaks, seconds after this chord starts.
    pub crest: [f32; 3],
    pub colour: usize,
}

impl Voicing {
    pub fn attacks(&self, lane: usize) -> bool {
        if self.ties[lane] != 0 {
            return false;
        }
        match self.change {
            Change::Chord => true,
            Change::Hold { lane: i, .. } => i != lane,
            Change::Resolve(i) => i == lane,
        }
    }
    pub fn starts_chord(&self) -> bool {
        !matches!(self.change, Change::Resolve(_))
    }
    pub(crate) fn sounding(self) -> [Strike; 3] {
        let mut upper = self.upper;
        if let Change::Hold { lane, from } = self.change {
            upper[lane].pitch = from;
        }
        upper
    }
}

#[derive(Clone, Copy, Default)]
pub struct Events {
    pub harmony: Option<Voicing>,
    pub melody: Option<Strike>,
    pub delay: f32,
    pub figure: Option<(Sound, Strike)>,
}

pub struct Ensemble {
    figures: Figures,
    pub bank: Bank,
    pub circuit: crate::circuit::Circuit,
    sustained: Analogue,
    strings: strings::Strings,
}
impl Ensemble {
    pub fn new(seed: u32, w: &Wave) -> Self {
        Self {
            figures: Figures::new(seed, w.rate),
            bank: Bank::new(seed ^ 0x123456ab, w),
            circuit: Default::default(),
            sustained: Analogue::new(seed),
            strings: strings::Strings::new(seed),
        }
    }
    pub fn prepare(&mut self, touch: [Touch; PLAYERS]) {
        self.bank.touch = touch;
        self.bank.prune();
        self.strings.prune();
    }
    pub fn bow_tone(&self) -> crate::timbre::Colour {
        self.strings.voice
    }
    pub fn chord_gains(&self) -> [f32; 3] {
        self.sustained.chord_gains()
    }
    pub fn hold(
        &mut self,
        notes: &[crate::synth::Note],
        night: f32,
        amount: f32,
        texture: usize,
        tone: crate::timbre::Colour,
        w: &Wave,
    ) {
        self.strings.voice = tone;
        self.strings.change(
            notes,
            tone.touch(self.bank.touch[Part::Bow as usize]),
            night,
            amount,
            texture,
            w,
        );
    }
    pub fn bridge(&mut self, notes: [i32; 3], weight: f32) -> [i32; 2] {
        self.sustained.bridge(notes, weight)
    }
    pub fn release(&mut self, w: &Wave) {
        self.figures.damp(0, w);
        self.sustained.release();
        self.strings.change(&[], Touch::default(), 0., 0., 4, w);
    }
    pub fn make_room(&mut self, pitch: i32, delay: f32, rate: f32) -> u32 {
        self.figures
            .yield_to(crate::release::Onset::note(pitch, delay), rate)
    }
    pub fn play(&mut self, events: Events, w: &Wave, cast: crate::timbre::Cast) -> bool {
        if let Some(chord) = events.harmony {
            if chord.starts_chord() {
                self.figures.damp(chord.chord.mask, w);
            }
            self.sustained.harmony(chord, cast);
            // A diffuse component of the chord shares the same pitches
            // and fingers. Only the shifted voices need a new excitation.
            let night = [0.24, 0.68, 0.08][chord.colour];
            let voices = chord.sounding();
            let upper: [_; 3] = std::array::from_fn(|i| {
                let v = voices[i];
                crate::synth::Note {
                    gate: None,
                    midi: v.pitch,
                    colour: crate::synth::Colour::Air,
                    velocity: v.velocity,
                    pan: v.pan,
                    gain: v.level
                        * if chord.bloom[i] > 1.1 {
                            0.47
                        } else {
                            [0.31, 0.39, 0.32][chord.colour]
                        },
                    rise: 1.02 * chord.bloom[i],
                    fall: 1.38,
                    tone: 0.47 + 0.41 * v.velocity,
                    delay: 0.17,
                }
            });
            self.strings.voice = cast.voice(7).physical();
            self.strings.change(
                &upper,
                cast.voice(7).physical().touch(Touch {
                    strike: 0.45,
                    metal: 0.57,
                    sustain: 0.7,
                }),
                night,
                0.,
                4,
                w,
            );
        }
        if let Some(n) = events.melody {
            self.sustained
                .prepare(n, events.delay, w.rate, cast.voice(5));
        }
        if let Some((sound, n)) = events.figure {
            return self.figures.note(sound, n, w, cast.voice(6).physical());
        }
        true
    }
    #[inline]
    pub fn render(&mut self, w: &Wave, m: Mix, levels: [f32; 9], motion: f32, trim: f32) -> Tracks {
        let [strings, solids, bass_level, keys, veil, _, _, _, wind] = levels;
        let mut parts = self.bank.tick(w, motion, veil, wind);
        let (wire, bar, hammer, bass) = self.bank.acoustic.tick();
        let (sub, keys_pad, riff) = self.circuit.process();
        for j in 0..2 {
            parts[Part::Bass as usize][j] =
                (bass[j] * (1. - 0.26 * m.sleep * m.settled) + sub[j]) * bass_level * 1.32 / trim
                    * 0.97;
            parts[Part::Pluck as usize][j] = wire[j] * strings * 0.79 + riff[j] * strings;
            parts[Part::Wood as usize][j] = bar[j] * solids * 1.10;
            parts[Part::Keys as usize][j] += (hammer[j] + keys_pad[j]) * keys * 1.1;
        }
        self.strings
            .tick(w, motion, veil, &mut parts[Part::Bow as usize]);
        let figure = self.figures.tick(w);
        for (channel, x) in parts[Part::Pluck as usize].iter_mut().zip(figure) {
            *channel += strings * x * m.neon;
        }
        if m.neon > 0. {
            self.sustained
                .play(w, m, [bass_level, veil, keys], &mut parts);
        }
        parts
    }
}
