//! Dynamics follow the phrase. No second arranger can replace the written tune.
#[derive(Default, Clone, Copy)]
pub struct Expression {
    pub lead: f32,
    pub cushion: f32,
    pub chord: f32,
}
impl Expression {
    pub fn write(section: usize, bar: usize) -> Self {
        let phrase = [0.94, 1., 0.81, 0.98][section];
        let ease = [0.93, 0.88, 0.96, 0.79, 1., 1.05, 1.02, 0.87][bar];
        Self {
            lead: phrase * ease,
            cushion: 1.07 - 0.14 * ease,
            chord: (1.21 - 0.45 * ease) * phrase,
        }
    }
}

// Written once per bar. These are two independent destinations, not
// measurements. A pause can open the room while the sound grows darker.
#[derive(Clone, Copy, Debug)]
pub struct Contour {
    pub light: f32,
    pub far: f32,
}
impl Default for Contour {
    fn default() -> Self {
        Self {
            light: 0.5,
            far: 0.5,
        }
    }
}
impl Contour {
    fn new(light: f32, far: f32) -> Self {
        Self {
            light: light.clamp(0.05, 0.95),
            far: far.clamp(0.05, 0.95),
        }
    }
    pub fn mix(self, to: Self, a: f32) -> Self {
        Self {
            light: self.light + a * (to.light - self.light),
            far: self.far + a * (to.far - self.far),
        }
    }
}
impl crate::movement::Moment {
    pub fn club(self) -> Contour {
        use crate::movement::Role::*;
        let p = self.pressure;
        let (colour, space) = match self.role {
            Space => (-0.11, 0.26),
            Suspend => (-0.06, 0.17),
            Recall => (0.02, -0.13),
            Rise => (0.10, -0.03),
            Close => (-0.09, 0.08),
            Mix => (-0.09, 0.08),
            _ => (0., 0.),
        };
        Contour::new(0.055 + 0.86 * p + colour, 0.82 - 0.60 * p + space)
    }
    pub fn neon(self) -> Contour {
        use crate::movement::Role::*;
        let p = self.pressure;
        let drift = match self.role {
            Space => 0.21,
            Suspend => 0.1,
            Recall => -0.19,
            _ => 0.,
        };
        Contour::new(0.14 + 0.69 * p - 0.33 * drift, 0.80 - 0.64 * p + drift)
    }
    pub fn quiet(self, sleep: bool, settled: f32) -> Contour {
        let p = self.pressure;
        if sleep {
            Contour::new(
                0.32 + 0.43 * p - 0.25 * settled,
                0.62 - 0.26 * p + 0.24 * settled,
            )
        } else {
            let returning = self.role == crate::movement::Role::Recall;
            Contour::new(
                0.20 + 0.57 * p - 0.04 * settled,
                0.82 - 0.68 * p - if returning { 0.14 } else { 0. },
            )
        }
    }
}
