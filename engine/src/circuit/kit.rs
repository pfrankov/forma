//! A kit identifies the actual skin, recorded strike and articulation.
//! The DJ may exchange cymbals in the blend, never stack two kick bodies.
use crate::sampler::{self, Zone};

#[derive(Clone, Copy)]
pub(crate) struct Kick {
    pub zone: Zone,
    pub base: f32,
    pub gate: f32,
    pub gain: f32,
    pub drive: f32,
    pub hz: f32,
    pub shell: f32,
}

pub(crate) fn kick(kit: u8) -> Kick {
    use sampler::{DRUM, DRY, EIGHT, NINE};
    // The base frequency is measured after the pitch sweep. Different
    // cuts of one machine can have different tails, even at equal pitch.
    let (zone, base, gate, gain, drive, hz, shell) = match kit {
        0 => (NINE[1], 52., 0.120, 0.98, 1.05, 12300., 0.14),
        1 => (DRY[0], 53., 0.152, 0.87, 0.46, 5720., 0.04),
        2 => (EIGHT[0], 51., 0.179, 1.03, 0.85, 8900., 0.061),
        3 => (NINE[0], 61., 0.162, 0.91, 0.64, 6480., 0.102),
        4 => (EIGHT[1], 51., 0.260, 0.99, 0.52, 4620., 0.042),
        5 => (DRUM[2], 43., 0.226, 1.12, 0.61, 5300., 0.122),
        6 => (DRY[1], 50., 0.165, 1.05, 0.43, 3400., 0.09),
        7 => (NINE[1], 52., 0.190, 1.03, 0.42, 4780., 0.104),
        8 => (DRUM[0], 70., 0.158, 1.15, 0.27, 8360., 0.152),
        9 => (DRUM[1], 85., 0.173, 1.14, 0.27, 7390., 0.133),
        10 => (DRUM[2], 43., 0.204, 0.99, 0.25, 7670., 0.129),
        11 => (EIGHT[1], 51., 0.178, 0.89, 0.24, 6820., 0.044),
        12 => (NINE[0], 61., 0.169, 1.02, 0.73, 13200., 0.139),
        13 => (NINE[1], 52., 0.179, 1.08, 0.69, 12200., 0.12),
        14 => (DRUM[2], 43., 0.144, 1.12, 0.69, 13400., 0.129),
        15 => (EIGHT[0], 51., 0.191, 1.06, 0.69, 12300., 0.065),
        _ => unreachable!(),
    };
    Kick {
        zone,
        base,
        gate,
        gain,
        drive,
        hz,
        shell,
    }
}

pub(super) fn colour(kit: u8) -> usize {
    [4, 1, 0, 2, 5, 2, 1, 0, 3, 6, 1, 5, 7, 2, 3, 6][kit as usize]
}

pub(super) fn contact(kit: u8, variant: usize) -> Zone {
    match kit {
        0 | 7 | 12 | 13 => sampler::NINE_TOP[0],
        1 | 4 | 15 => sampler::RIM[0],
        3 | 5 | 8..=10 | 14 => sampler::FRAME[variant],
        2 => sampler::MUTED[variant],
        6 | 11 => sampler::LOG[variant],
        _ => unreachable!(),
    }
}

// A closed pedal, a loose cymbal and a short electronic hat can share
// a peak level but have very different energy over an eighth note.
#[derive(Clone, Copy)]
pub(super) struct Cymbal {
    pub zone: Zone,
    pub level: f32,
    pub speed: f32,
    pub length: f32,
    pub cutoff: f32,
}
impl Cymbal {
    /// For a played kit the foot closes the two cymbals on the beat.
    /// On the upstroke, let the edge ring until the next stroke. The
    /// pedalled stroke, light grazing and wide opening are different takes.
    pub fn stick(id: u8, open: bool, grazing: bool, take: usize) -> Self {
        use sampler::{FOOT, HAT, LOOSE, WASH};
        let variant = usize::from(id % 4);
        let (zone, level, length) = if open {
            (WASH[take], 0.39, 1.)
        } else if grazing {
            (LOOSE[take], 0.38, 0.93)
        } else if variant == 0 || variant == 3 {
            (FOOT[take], 0.85, 1.)
        } else {
            (HAT[take], 0.98, 1.)
        };
        Self {
            zone,
            level,
            length,
            speed: [1.039, 0.985, 0.927, 1.076][variant],
            cutoff: [15300., 14700., 16200., 15700.][variant],
        }
    }
    pub fn for_kit(id: u8, open: bool, take: usize) -> Self {
        use sampler::{AIR, CLOSED, FOOT, HAT, LOOSE, OPEN, WASH};
        // Keep the actual metal and its pitch with this deck through a blend.
        let (closed, raised, speed, length, cutoff) = match id {
            0 => ((HAT[take], 0.91), (LOOSE[take], 0.54), 1.01, 0.89, 9400.),
            1 => ((FOOT[take], 0.93), (AIR[0], 0.43), 1.04, 0.97, 8800.),
            2 => ((HAT[take], 0.85), (WASH[take], 0.33), 0.95, 0.81, 10600.),
            3 => ((CLOSED[0], 1.43), (OPEN[0], 0.54), 0.98, 1.04, 11500.),
            4 => ((CLOSED[0], 1.55), (OPEN[1], 0.51), 0.83, 1.21, 8450.),
            5 => ((HAT[take], 0.78), (AIR[1], 0.49), 0.89, 1.18, 9500.),
            6 => ((FOOT[take], 0.71), (WASH[take], 0.33), 1.05, 1.25, 8050.),
            7 => ((HAT[take], 0.83), (LOOSE[take], 0.62), 0.94, 1.13, 8800.),
            8 => ((FOOT[take], 0.81), (WASH[take], 0.28), 1.04, 1.12, 9300.),
            9 => ((CLOSED[0], 1.52), (OPEN[1], 0.43), 1.03, 1.04, 10700.),
            10 => ((HAT[take], 0.79), (LOOSE[take], 0.38), 0.97, 1.16, 9350.),
            11 => ((CLOSED[0], 1.45), (AIR[0], 0.55), 1.03, 1.23, 10600.),
            12 => ((CLOSED[0], 1.45), (OPEN[1], 0.53), 0.99, 1.24, 10800.),
            13 => ((CLOSED[0], 1.52), (AIR[0], 0.51), 1.06, 1.08, 11000.),
            14 => ((FOOT[take], 0.84), (WASH[take], 0.35), 0.94, 1.02, 9000.),
            15 => ((HAT[take], 0.78), (LOOSE[take], 0.36), 1.07, 0.86, 11500.),
            _ => unreachable!(),
        };
        let (zone, level) = if open { raised } else { closed };
        Self {
            zone,
            level,
            speed,
            length,
            cutoff,
        }
    }
    pub fn section(
        ground: crate::development::Ground,
        kit: u8,
        open: bool,
        grazing: bool,
        take: usize,
    ) -> Self {
        use crate::development::Ground;
        if ground == Ground::Changes {
            return Self::stick(kit, open, grazing, take);
        }
        let mut hat = Self::for_kit(kit, open, take);
        if ground == Ground::Figure {
            hat.cutoff *= 0.63;
            if open {
                hat.level *= 0.47;
            }
        } else if ground == Ground::Pedal && open {
            hat.level *= 0.52;
        }
        hat
    }
    pub fn blend(self, next: Self, t: f32) -> [(Self, f32); 2] {
        if self.zone.index != next.zone.index {
            return [(self, (1. - t).sqrt()), (next, t.sqrt())];
        }
        // Identical recordings would comb or double. One voice instead,
        // smoothly changing the registration of consecutive strokes.
        let mix = |a: f32, b: f32| a + t * (b - a);
        let both = Self {
            zone: self.zone,
            level: mix(self.level, next.level),
            speed: mix(self.speed, next.speed),
            length: mix(self.length, next.length),
            cutoff: mix(self.cutoff, next.cutoff),
        };
        [(both, 1.), (next, 0.)]
    }
}
