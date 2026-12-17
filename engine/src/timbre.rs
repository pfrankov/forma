//! A score owns its instruments until their individual handovers. The five
//! numbers below are physical controls, sampled once per piece. Selecting a
//! performer must never advance the composer or any of the per-note streams.
use crate::{acoustic::Touch, synth::Random};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Voice(u16);

#[derive(Clone, Copy, Default)]
pub struct Colour {
    pub family: u8,
    /// Hardness of the striker / air pressure at the reed.
    pub edge: f32,
    /// Displacement of contact or pickup along the vibrating length.
    pub point: f32,
    /// Frequency-dependent damping and brightness of the body.
    pub brightness: f32,
    /// How fast energy is admitted and allowed to leave.
    pub rise: f32,
    pub ring: f32,
}

impl Voice {
    pub fn id(self) -> f32 {
        self.0 as f32
    }
    pub fn family(self) -> u8 {
        if self.0 == 0 {
            0
        } else {
            ((self.0 - 1) / 64 + 1) as u8
        }
    }
    fn draw(r: &mut Random, avoid: [Self; 4]) -> Self {
        // Six sound families. Exclude the previous two occupants and the
        // current foreground instrument, even if the source bank changes.
        let mut mask = 63u32;
        for v in avoid {
            if v.0 != 0 {
                mask &= !(1 << (v.family() - 1));
            }
        }
        for _ in 0..r.next() % mask.count_ones() {
            mask &= mask - 1;
        }
        let bank = mask.trailing_zeros() as u16;
        Self(1 + bank * 64 + (r.next() as u16 & 63))
    }
    pub fn physical(self) -> Colour {
        if self.0 == 0 {
            return Colour::default();
        }
        let family = self.family();
        let slot = (self.0 - 1) & 63;
        let control = |n: u32| [-1., -0.33, 0.33, 1.][((slot >> n) & 3) as usize];
        let (touch, size, decay) = (control(0), control(2), control(4));
        // The six families differ in how a tone begins AND how it evolves.
        // Contact, geometry and losses remain separately selectable.
        let [edge, point, brightness, rise, ring] = match family {
            1 => [-0.55, 0.26, -0.46, 0.54, 0.42],  // soft, warm body
            2 => [0.57, -0.41, 0.34, -0.49, -0.31], // firm and dry
            3 => [-0.19, 0.61, -0.09, -0.34, 0.15], // centre contact
            4 => [0.04, -0.53, 0.32, 0.64, 0.47],   // slow, open
            5 => [0.37, 0.19, -0.38, -0.20, -0.53], // short, dense
            _ => [0.13, -0.08, 0.55, 0.01, 0.08],   // bright edge
        };
        Colour {
            family,
            edge: edge + 0.40 * touch,
            point: point + 0.36 * size,
            brightness: brightness + 0.29 * size + 0.14 * touch,
            rise: rise - 0.32 * touch,
            ring: ring + 0.43 * decay,
        }
    }
}
impl Colour {
    pub fn rise_scale(self) -> f32 {
        1. + 0.46 * self.rise
    }
    pub fn touch(self, t: Touch) -> Touch {
        Touch {
            strike: (t.strike + 0.32 * self.edge).clamp(0., 1.),
            metal: (t.metal + 0.34 * self.brightness).clamp(0., 1.),
            sustain: (t.sustain + 0.30 * self.ring).clamp(0., 1.),
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Cast([Voice; 8]);
impl Cast {
    pub fn voice(self, row: u8) -> Voice {
        self.0[row as usize]
    }
    fn next(self, earlier: Self, seed: u32, bar: u32, mode: u8) -> Self {
        let mut next = Self::default();
        for row in [5, 6, 7, 4, 0, 1, 2, 3] {
            let mut r = Random::at(seed, bar, 0xb83a_6600 + u32::from(mode) * 16 + row as u32);
            next.0[row] = Voice::draw(
                &mut r,
                [
                    self.0[row],
                    earlier.0[row],
                    next.0[5],
                    match row {
                        5 => self.0[6],
                        6 => self.0[5],
                        _ => Voice::default(),
                    },
                ],
            );
        }
        next
    }
    fn owners(self, to: Self, mask: u32) -> Self {
        let mut current = self;
        if mask & 1 != 0 {
            current.0[..5].copy_from_slice(&to.0[..5]);
        }
        if mask & 2 != 0 {
            current.0[5] = to.0[5];
            current.0[7] = to.0[7];
        }
        if mask & 4 != 0 {
            current.0[6] = to.0[6];
        }
        current
    }
}

/// One book for all four modes. Never colour an outgoing part with
/// the incoming player's controls while both share the same harmony.
#[derive(Clone, Default)]
pub struct Casting {
    last: Cast,
    current: Cast,
    incoming: Option<Cast>,
    pub active: Cast,
    #[cfg(test)]
    pub audition: Option<(usize, u16)>,
}
impl Casting {
    pub fn begin(&mut self, seed: u32, bar: u32, mode: u8) {
        if let Some(pending) = self.incoming.take() {
            self.accept(pending);
        }
        let new = self.current.next(self.last, seed, bar, mode);
        self.accept(new);
    }
    fn accept(&mut self, cast: Cast) {
        self.last = self.current;
        self.current = cast;
        self.active = cast;
        #[cfg(test)]
        if let Some((row, id)) = self.audition {
            assert!(row < 8 && (1..=384).contains(&id));
            self.active.0[row] = Voice(id);
        }
    }
    pub fn blend(&mut self, seed: u32, bar: u32, age: Option<u32>, owners: u32) {
        // A queued cue can follow a segue without any bar in between.
        if (age.is_none() || age == Some(0))
            && let Some(played) = self.incoming.take()
        {
            self.accept(played);
        }
        if age.is_some() {
            let to = *self
                .incoming
                .get_or_insert_with(|| self.current.next(self.last, seed, bar, 2));
            self.active = self.current.owners(to, owners);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_cue_at_the_last_handoff_keeps_the_middle_record() {
        let mut x = Casting::default();
        x.begin(9, 1, 2);
        let a = x.active;
        x.blend(9, 8, Some(0), 0);
        x.blend(10, 11, Some(3), 7);
        let b = x.active;
        x.blend(11, 12, Some(0), 0);
        assert_eq!(x.active, b);
        x.blend(11, 14, Some(2), 7);
        let c = x.active;
        for row in 0..8 {
            let f = c.voice(row).family();
            assert_ne!(f, b.voice(row).family());
            assert_ne!(f, a.voice(row).family());
        }
        assert_ne!(b.voice(5).family(), c.voice(6).family());
        assert_ne!(b.voice(6).family(), c.voice(5).family());
        x.blend(11, 16, None, 0);
        assert_eq!(x.active, c);
    }
    #[test]
    fn owners_follow_the_score_and_repeated_draws_cannot_repeat_a_family() {
        let mut x = Casting::default();
        x.begin(72, 1, 2);
        let a = x.active;
        x.blend(72, 33, Some(0), 2);
        let lead = x.active.voice(5);
        assert_ne!(lead.family(), a.voice(5).family());
        assert_eq!(x.active.voice(4), a.voice(4));
        assert_eq!(x.active.voice(6), a.voice(6));
        x.blend(9, 39, Some(6), 3);
        assert_eq!(lead, x.active.voice(5));
        assert_ne!(x.active.voice(4).family(), a.voice(4).family());
        x.blend(8, 42, Some(9), 7);
        let b = x.active;
        x.blend(11, 49, None, 0);
        assert_eq!(b, x.active);
        for mode in 0..4 {
            for i in 0..32 {
                x.begin(72, i, mode);
                for row in 0..8 {
                    let v = x.active.voice(row);
                    assert_ne!(v.family(), x.last.voice(row).family());
                    if row != 5 {
                        assert_ne!(v.family(), x.active.voice(5).family())
                    }
                    assert!((1.0..=384.).contains(&v.id()));
                    let p = v.physical();
                    for a in [p.edge, p.point, p.brightness, p.rise, p.ring] {
                        assert!(a.abs() <= 1.)
                    }
                }
            }
        }
    }
}
