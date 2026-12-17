//! One air column, even while the fingers change pitch. Pressure follows
//! the written accent over the note. Air, brightness and pitch relax together.
#[derive(Clone, Copy, Default)]
pub(super) struct Breath {
    pub speed: f32,
    progress: f32,
    force: f32,
    phase: f32,
    vibrato: f32,
    depth: f32,
    start: f32,
}
impl Breath {
    pub fn new(event: super::Event, rate: f32) -> Self {
        let force = event.zone.pressure;
        if force == 0. {
            return Self::default();
        }
        let duration = event.env.gate;
        let depth = ((duration - 0.17) * 3.).clamp(0., 1.);
        Self {
            speed: 1. / (rate * duration.max(0.04)),
            progress: 0.,
            force,
            phase: 0.,
            vibrato: (4.6 + 0.84 * force) / rate,
            depth,
            start: if event.zone.wind_from > 0 { 1. } else { 0.78 },
        }
    }

    /// The tongue has not closed. Continue the oscillation at the
    /// actual delayed attack, including the previous note's pressure.
    pub fn join(&mut self, previous: Self, delay: u32) {
        let mut at = previous;
        at.phase += previous.vibrato * delay as f32;
        at.progress = (at.progress + previous.speed * delay as f32).min(1.);
        self.phase = at.phase;
        let previous_pressure = at.tick().0 * previous.force;
        self.start = (1. + 0.48 * (previous_pressure - self.force)).clamp(0.72, 1.21);
    }

    /// Return air pressure and relative speed of the tape. No modulation
    /// of a passing flick. A longer note first opens, then leans away.
    #[inline]
    pub fn tick(&mut self) -> (f32, f32) {
        let t = self.progress;
        self.progress = (t + self.speed).min(1.);
        self.phase += self.vibrato;
        let wave =
            crate::oscillator::curve(self.phase) * self.depth * (2. * t - 0.43).clamp(0., 1.);
        let arch = 4. * t * (1. - t);
        let pressure = 1.
            + (self.start - 1.) * (1. - 3. * t).max(0.)
            + self.depth * (0.29 * arch * self.force - t * t * (0.60 - 0.24 * self.force))
            + 0.055 * wave;
        (pressure, 0.008 * wave + 0.018 * (pressure - 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::{Event, TENOR};

    #[test]
    fn only_a_held_wind_note_sways_and_the_next_fingering_inherits_its_phase() {
        for rate in [44100., 48000., 96000.] {
            let mut note = Event {
                zone: TENOR[0],
                ..Default::default()
            };
            note.env.gate = 0.58;
            assert_eq!(Breath::new(note, rate).speed, 0.);
            note.zone.pressure = 0.91;
            let mut tone = Breath::new(note, rate);
            let steps = (note.env.gate * rate) as usize;
            let mut peak = 0f32;
            let mut low = 0f32;
            let mut high = 0f32;
            for _ in 0..steps {
                let (air, detune) = tone.tick();
                assert!((0.4..1.4).contains(&air) && detune.abs() < 0.025);
                peak = peak.max(air);
                low = low.min(detune);
                high = high.max(detune);
            }
            assert!(peak > 1.12 && tone.tick().0 < 0.8);
            assert!(low < -0.004 && high > 0.004);
            let mut turn = note;
            turn.env.gate = 0.11;
            turn.zone.wind_from = 54;
            let mut next = Breath::new(turn, rate);
            next.join(tone, 96);
            assert!((next.phase - (tone.phase + 96. * tone.vibrato)).abs() < 1e-6);
            assert!(next.start < 1.);
            for _ in 0..(0.08 * rate) as usize {
                next.tick();
            }
            assert_eq!(next.tick(), (1., 0.));
        }
    }
}
