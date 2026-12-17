//! Each bag excludes a bounded window of *audible choices*. Choosing the
//! rank among free values has a fixed upper bound and needs no retries.
use crate::synth::Random;

#[derive(Clone)]
struct Recent<const N: usize> {
    slots: [u8; N],
    head: usize,
    used: u32,
}
impl<const N: usize> Default for Recent<N> {
    fn default() -> Self {
        Self {
            slots: [u8::MAX; N],
            head: 0,
            used: 0,
        }
    }
}
impl<const N: usize> Recent<N> {
    fn draw(&mut self, count: u8, r: &mut Random) -> u8 {
        debug_assert!(count as usize > N && count <= 32);
        let mut available = (u32::MAX >> (32 - count)) & !self.used;
        let k = r.next() % available.count_ones();
        for _ in 0..k {
            available &= available - 1;
        }
        let choice = available.trailing_zeros() as u8;
        let prior = self.slots[self.head];
        if prior != u8::MAX {
            self.used &= !(1 << prior);
        }
        self.used |= 1 << choice;
        self.slots[self.head] = choice;
        self.head = (self.head + 1) % N;
        choice
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    pub tone: u8,
    pub kit: u8,
    pub rhythm: u8,
    pub form: u8,
    pub motif: u8,
}
#[derive(Default, Clone)]
pub struct Memory {
    tone: Recent<6>,
    kit: Recent<2>,
    rhythm: Recent<8>,
    form: Recent<6>,
    motif: Recent<5>,
    blends: Recent<4>,
}
impl Memory {
    pub fn next(&mut self, r: &mut Random) -> Program {
        Program {
            tone: self.tone.draw(9, r),
            kit: self.kit.draw(4, r),
            rhythm: self.rhythm.draw(16, r),
            form: self.form.draw(16, r),
            motif: self.motif.draw(8, r),
        }
    }
    pub fn transition(&mut self, r: &mut Random) -> Transition {
        use Transition::*;
        [Glide, Echo, Filter, Percussion, Early, Late][self.blends.draw(6, r) as usize]
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Transition {
    #[default]
    Glide,
    Echo,
    Filter,
    Percussion,
    Early,
    Late,
}
impl Transition {
    pub fn swap(self, bars: u32) -> u32 {
        match self {
            Self::Early => bars / 4,
            Self::Late => 3 * bars / 4,
            _ => bars / 2,
        }
    }
    // Exchange upper voices before or after the bass, never on its bar.
    // The handoff always lies strictly inside the requested blend.
    pub fn harmony(self, bars: u32) -> u32 {
        match self {
            Self::Early | Self::Late => bars / 2,
            Self::Filter | Self::Glide => bars / 4,
            Self::Echo | Self::Percussion => 3 * bars / 4,
        }
    }
    // The repeated figure joins the third boundary, so either the
    // old or the new motif always crosses the bass exchange.
    pub fn figure(self, bars: u32) -> u32 {
        match self {
            Self::Early | Self::Filter | Self::Glide => 3 * bars / 4,
            Self::Late | Self::Echo | Self::Percussion => bars / 4,
        }
    }
    pub fn phase(self, bar: u32, bars: u32) -> f32 {
        let split = self.swap(bars) as f32;
        let i = bar as f32 + 0.5;
        if i < split {
            0.5 * i / split
        } else {
            0.5 + 0.5 * (i - split) / (bars as f32 - split)
        }
    }
}
impl Program {
    pub fn role(self) -> usize {
        ((self.tone + 1) % 3) as usize
    }
    pub fn entry(self, bar: u32) -> u32 {
        // A new record can start under another bass. Its first independent
        // phrase retains the registration of the opening ensemble.
        let map = [[0, 1, 2, 3], [0, 2, 1, 3], [0, 1, 3, 2], [0, 2, 3, 1]];
        map[(self.form / 4) as usize][(bar / 8 % 4) as usize]
    }
    pub fn sequence(self, bar: u32, period: u32, keys: u16, low: u16) -> (u16, u16) {
        if bar % 8 == 7 || period == 3 && bar % 8 < 4 {
            return (keys, low);
        }
        match self.form % 4 {
            // A phrase anchor, a Euclidean counter-rhythm, a displaced
            // answer, or a half-time line. The kick grid stays put.
            1 if bar % 4 >= 2 => {
                let mask = euclidean(if bar % 2 == 1 { 3 } else { 5 }, 1 + self.rhythm % 3);
                let lower = (low & 0x000f) | (mask & 0xeeee & 0xfff0);
                (keys, lower)
            }
            2 if bar % 4 == 1 || bar % 4 == 2 => {
                let top = (keys & 0x003f) | ((keys & 0x7fc0) << 1);
                (top, low)
            }
            3 if bar % 4 >= 2 => {
                let lo = (low & 0x000f)
                    | if bar % 2 == 1 {
                        (1 << 9) | (1 << 14)
                    } else {
                        1 << 10
                    };
                (keys, lo)
            }
            _ => (keys, low),
        }
    }
}

/// A balanced binary cycle on a 16th-note grid. The rotation places
/// the attacks without adding another musician to the stage.
fn euclidean(pulses: u8, rotation: u8) -> u16 {
    let mut mask = 0u16;
    for k in 0..16 {
        if k * pulses % 16 < pulses {
            mask |= 1 << k;
        }
    }
    mask.rotate_left(rotation as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_windows_even_with_a_repeated_seed() {
        let mut memory = Memory::default();
        let mut prior = std::collections::VecDeque::new();
        let mut r = Random::new(32768);
        for i in 0..12000 {
            if i % 3 == 0 {
                r = Random::new(44);
            }
            let p = memory.next(&mut r);
            let b = memory.transition(&mut r);
            for (index, (old, transition)) in prior.iter().enumerate() {
                let old: &Program = old;
                assert_ne!(old.rhythm, p.rhythm);
                if index < 6 {
                    assert_ne!(old.tone, p.tone);
                    assert_ne!(old.form, p.form);
                }
                if index < 5 {
                    assert_ne!(old.motif, p.motif);
                }
                if index < 4 {
                    assert_ne!(*transition, b);
                }
                if index < 2 {
                    assert_ne!(old.kit, p.kit);
                }
            }
            prior.push_front((p, b));
            prior.truncate(8);
        }
    }
    #[test]
    fn rotating_balanced_cycles_preserves_durations() {
        for count in 1..=16 {
            for shift in 0..16 {
                let m = euclidean(count, shift);
                assert_eq!(m.count_ones(), count as u32);
                let mut min = 16;
                let mut max = 0;
                for i in 0..16 {
                    if m & (1 << i) != 0 {
                        let d = 1 + m.rotate_right(i + 1).trailing_zeros();
                        min = min.min(d);
                        max = max.max(d);
                    }
                }
                assert!(max - min <= 1);
            }
        }
    }
}
