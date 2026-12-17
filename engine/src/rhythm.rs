//! Notated time and performed time share a score, not an envelope.
//! A value counts thirty-seconds of a whole note (8 to the quarter).
//! The onset lattice is sixteenths. Halving a step changes its gate only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Art {
    #[default]
    Plain,
    Short,
    Line,
    Landing,
    Sync,
    Resolution,
    Pickup,
    Damped,
    Harmonic,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Value {
    pub units: u8,
    pub art: Art,
    /// One-based grid position crossed by the accent. 17 is the next bar.
    pub across: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gate {
    pub note: Value,
    pub seconds: f32,
}
impl Value {
    pub const fn new(units: u8, art: Art) -> Self {
        Self {
            units,
            art,
            across: 0,
        }
    }
    pub fn sync(at: u8, units: u8) -> Self {
        let beat = (at / 4 + 1) * 4;
        debug_assert!(!at.is_multiple_of(4) && units > (beat - at) * 2);
        Self {
            units,
            art: Art::Sync,
            across: beat + 1,
        }
    }
    pub fn play(self, step: u8, beat: f32, swing: f32, touch: f32) -> Gate {
        Gate {
            note: self,
            seconds: span(step, self.units, beat, swing) * touch,
        }
    }
}

// Every pair still adds up to exactly an eighth. For an odd number
// of half-steps, take half of the actual (long or short) last step.
pub fn span(step: u8, units: u8, beat: f32, swing: f32) -> f32 {
    let fraction = [0., 0.5, 1., 0.5][units as usize % 4];
    let skew = if step.is_multiple_of(2) {
        swing
    } else {
        -swing
    };
    (0.5 * units as f32 + skew * fraction) * 0.25 * beat
}

// Spacing to the next onset of this hand. At the bar line start with
// silence, unless the score has explicitly joined two bars.
pub fn gap(mask: u16, at: u8) -> u8 {
    let later = mask as u32 & !((2u32 << at) - 1);
    later.trailing_zeros().min(16) as u8 - at
}

pub fn fit(wanted: u8, room: u8) -> u8 {
    let limit = wanted.min(room);
    debug_assert!(limit > 0);
    match limit {
        1..=4 => limit,
        5 => 4,
        6..=7 => 6,
        8..=11 => 8,
        12..=15 => 12,
        16..=23 => 16,
        24..=31 => 24,
        32..=47 => 32,
        _ => 48,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subdivisions_obey_the_actual_swung_clock() {
        for bpm in [38., 60., 96., 126., 140.] {
            let beat = 60. / bpm;
            for swing in [0., 0.022, 0.135, 0.16] {
                for start in 0..16 {
                    let mut elapsed = 0.;
                    for units in 1..=48 {
                        let index = start + (units - 1) / 2;
                        elapsed += beat / 8.
                            * if index % 2 == 0 {
                                1. + swing
                            } else {
                                1. - swing
                            };
                        assert!((span(start, units, beat, swing) - elapsed).abs() < 0.000009);
                    }
                    assert!((span(start, 8, beat, swing) - beat).abs() < 1e-6);
                    assert_eq!(gap(1 << start, start), 16 - start);
                }
            }
        }
    }
}
