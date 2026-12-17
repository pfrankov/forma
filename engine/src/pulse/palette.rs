//! The two keyboards, bass and percussion are cast as a unit. A record
//! keeps that identity through all of its phrases and both handoffs.
use super::{Style, Track};
use crate::instruments::club::{Bass, Low, Patch};
impl Track {
    pub fn registration(&self) -> usize {
        self.program.role()
    }
    pub fn first_voice(&self) -> usize {
        // A two-accent minimal cell can be phrased as one filter line.
        // Other cells retain the authored keyboard registration.
        if (self.program.rhythm + self.program.motif) % 4 == 2 {
            3
        } else if self.style == Style::Minimal && self.program.rhythm % 4 == 1 {
            (self.registration() + 1) % 3
        } else {
            self.registration()
        }
    }
    pub fn keyboard(&self) -> Patch {
        self.timbre(self.voice)
    }
    pub fn timbre(&self, index: usize) -> Patch {
        use crate::development::Ground;
        use Patch::*;
        (match self.development.ground {
            Ground::Figure => [Breath, RoundHorn, Brass, Choir],
            Ground::Pedal => [Pearl, FeltPulse, Pearl, FeltPulse],
            Ground::Changes => [Grand, Wurlitzer, FmPiano, Felt],
            Ground::Cell => match self.style {
                Style::Minimal => [Pulse, Acid, Round, Mallet],
                Style::Dub => [Cloud, Drawbars, Stab, Harp],
                Style::Deep => [Wurlitzer, Felt, Strings, Clean],
                Style::House => [FmPiano, Clavi, Guitar, Grand],
            },
        })[index]
    }
    pub fn shadow(&self) -> Patch {
        use crate::development::Ground;
        use Patch::*;
        let alt = (self.development.pattern + self.reply) % 2 == 1;
        match self.development.ground {
            Ground::Figure => return if alt { FeltPulse } else { Pearl },
            Ground::Pedal => {
                return [Breath, RoundHorn, Brass, Choir]
                    [usize::from((self.development.voicing + self.reply) % 4)];
            }
            Ground::Changes => return if alt { Tenor } else { Harmon },
            Ground::Cell => {}
        }
        if self.reply == 0 {
            return (match self.style {
                Style::Minimal => [Round, Pulse, Acid, Pulse],
                Style::Dub => [Stab, Cloud, Drawbars, Cloud],
                Style::Deep => [Felt, Wurlitzer, Felt, Wurlitzer],
                Style::House => [Clean, Wurlitzer, Clavi, Guitar],
            })[self.voice];
        }
        (match self.style {
            Style::Minimal => [Cloud, Drawbars, Stab, Mallet, Clavi, Round, Acid, Pulse],
            Style::Dub => [Cloud, Clean, Drawbars, Stab, Harp, Round, Clavi, Pulse],
            Style::Deep => [
                Clean, Felt, Wurlitzer, Strings, Drawbars, Grand, Clavi, Harp,
            ],
            Style::House => [
                Clavi, Guitar, Clean, Grand, Wurlitzer, Drawbars, Stab, FmPiano,
            ],
        })[usize::from(self.reply - 1)]
    }
    pub fn bass(&self, (note, rule): (crate::instruments::Strike, u8)) -> Bass {
        let sound = self.low_sound();
        Bass { note, rule, sound }
    }
    fn bassists(&self) -> &'static [Low] {
        use crate::development::Ground;
        use Low::*;
        match self.development.ground {
            Ground::Figure | Ground::Pedal => return &[Sub, Square, Hollow],
            Ground::Changes => return &[Picked, Upright, Finger, Sub],
            Ground::Cell => {}
        }
        match self.style {
            Style::Minimal => &[Square, Hollow, Muted],
            Style::Dub => &[Sub, Hollow, Reed],
            Style::Deep => &[Upright, Finger, Picked],
            Style::House => &[Picked, Square, Sub, Upright],
        }
    }
    pub fn low_sound(&self) -> Low {
        self.bassists()[self.low]
    }
    // Place the drum's resonant tail on the tonic or its fifth, in
    // the lowest useful register. It stays put as the chords change.
    pub fn kick_note(&self) -> i32 {
        let root = super::in_register(self.key + 9, 27);
        if root <= 33 { root } else { root - 5 }
    }
    pub fn kit(&self) -> u8 {
        // Same drum player as the bass. The top can change continuously
        // in a blend. The one downbeat has a body and a short contact sound.
        4 * self.style as u8 + self.drum as u8
    }
}

// Timbres are cast after the rhythmic role is settled. Two different
// program numbers can address the very same instrument. Exclude the
// previous record and the last visit to this style without drawing any
// new numbers for rhythm, articulation or keys.
#[derive(Clone, Copy)]
struct Heard {
    patch: Patch,
    reply: Patch,
    drum: u8,
    low: Low,
}
#[derive(Default, Clone)]
pub(super) struct Palette {
    last: Option<Heard>,
    styles: [Option<Heard>; 4],
    earlier: [Option<Heard>; 4],
}
impl Palette {
    pub fn cast(&mut self, mut track: Track) -> Track {
        let i = track.style as usize;
        let avoid = [self.last, self.styles[i]];
        let visits = [self.last, self.styles[i], self.earlier[i]];
        let hand = track.first_voice();
        let direction = 1 + 2 * usize::from((track.program.tone / 3) % 2);
        // Include the *other* hand in the exclusion set. Otherwise the
        // retiring soloist could play the very next record's answer.
        let mut best = (u8::MAX, hand);
        for step in 0..4 {
            let index = (hand + direction * step) % 4;
            let p = track.timbre(index);
            let repeats = |v: Heard| v.patch == p || v.reply == p;
            let cost = 8 * u8::from(self.last.is_some_and(repeats))
                + 4 * u8::from(self.styles[i].is_some_and(|v| v.patch == p))
                + 2 * u8::from(self.earlier[i].is_some_and(|v| v.patch == p))
                + u8::from(self.styles[i].is_some_and(|v| v.reply == p));
            if cost < best.0 {
                best = (cost, index)
            }
        }
        track.voice = best.1;
        let entry = (track.program.motif + track.program.form) % 8;
        for index in 0..=8 {
            track.reply = if index == 0 {
                0
            } else {
                1 + (entry + index - 1) % 8
            };
            let other = track.shadow();
            if other != track.keyboard()
                && avoid
                    .iter()
                    .flatten()
                    .all(|p| p.patch != other && p.reply != other)
            {
                break;
            }
        }
        for step in 0..4 {
            track.drum = (track.program.kit as usize + step) % 4;
            if visits.iter().flatten().all(|x| {
                use crate::circuit::kit::kick;
                kick(x.drum).zone.index != kick(track.kit()).zone.index
            }) {
                break;
            }
        }
        // Rhythm, kit and keyboard each have their own history. Avoid
        // recalling the same bassist when a style comes round again.
        let low = track.low;
        let count = track.bassists().len();
        for step in 0..count {
            track.low = (low + step) % count;
            if avoid.iter().flatten().all(|x| x.low != track.low_sound()) {
                break;
            }
        }
        self.last = Some(Heard {
            low: track.low_sound(),
            patch: track.keyboard(),
            reply: track.shadow(),
            drum: track.kit(),
        });
        self.earlier[i] = self.styles[i];
        self.styles[i] = self.last;
        track
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pulse::program::Memory;
    use crate::synth::Random;

    #[test]
    fn actual_sounds_change_even_after_a_full_rotation_and_the_grid_survives() {
        let mut generator = Random::new(51721);
        let mut palette = Palette::default();
        let mut memory = Memory::default();
        let mut same = [None; 4];
        let mut previous = None;
        let mut replaced = 0;
        for n in 0..2400 {
            let i = if n % 16 < 8 { n % 4 } else { 0 };
            let style = [Style::Minimal, Style::Dub, Style::Deep, Style::House][i];
            let program = memory.next(&mut generator);
            let mut original = Track::new(
                style,
                34,
                &mut generator,
                program,
                crate::movement::Movement::pulse(48, 16, 0, 0),
            );
            let before = palette.last;
            let mut assigned = palette.cast(original);
            assert_ne!(assigned.keyboard(), assigned.shadow());
            if let Some(old) = before {
                assert_ne!(assigned.shadow(), old.reply);
                assert_ne!(assigned.keyboard(), old.reply);
                assert_ne!(assigned.shadow(), old.patch);
            }
            let palette = (assigned.keyboard(), assigned.kit());
            for (patch, drum) in [previous, same[i]].into_iter().flatten() {
                assert_ne!(palette.0, patch);
                assert_ne!(palette.1, drum);
                use crate::circuit::kit::kick;
                assert_ne!(kick(palette.1).zone.index, kick(drum).zone.index);
            }
            replaced += usize::from(original.keyboard() != assigned.keyboard());
            original.arrange(0.73, false);
            assigned.arrange(0.73, false);
            assert_eq!(original.sequence_masks, assigned.sequence_masks);
            previous = Some(palette);
            same[i] = previous;
        }
        assert!(replaced > 0);
    }
}
