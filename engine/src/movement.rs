//! Shared long-range score. The map fixes the dramatic destination and the
//! length of each passage, never the unsounded pitches or the next draw.
//! There is no planning on a sample clock and no unbounded history.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Role {
    #[default]
    Theme = 1,
    Response,
    Rise,
    Crest,
    Space,
    Recall,
    Close,
    Mix,
    Suspend,
    Drift,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Section {
    pub role: Role,
    pub end: u8, // exclusive, from the first independent bar
    pub level: u8,
}
pub const CAPACITY: usize = 9;
#[derive(Default, Clone, Copy, Debug)]
pub struct Movement {
    pub sections: [Section; CAPACITY],
    pub used: u8,
    enter: u8,
    pub initial: u8,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Moment {
    pub role: Role,
    pub index: u8,
    pub at: u8,
    pub offset: u8,
    pub left: u8,
    pub pressure: f32,
}

impl Movement {
    fn new(enter: u8, initial: u8) -> Self {
        Self {
            enter,
            initial,
            ..Default::default()
        }
    }
    fn end(&self) -> u8 {
        if self.used > 0 {
            self.sections[self.used as usize - 1].end
        } else {
            0
        }
    }
    fn section(&mut self, role: Role, bars: u8, level: u8) {
        if bars > 0 {
            self.sections[self.used as usize] = Section {
                role,
                end: self.end() + bars,
                level,
            };
            self.used += 1;
        }
    }
    pub fn pulse(span: u32, blend: u32, enter: u32, voice: u8) -> Self {
        use Role::*;
        let mut x = Self::new(enter as u8, 36);
        let free = (span - blend) as u8;
        let peak = if voice.is_multiple_of(2) { 92 } else { 86 };
        // One short record may have only four four-bar sentences. Stretch
        // the middle of longer ones, without repeating a 32-bar template.
        if free < 24 {
            x.section(Theme, 4, 48);
            x.section(Crest, 4, peak);
            if voice.is_multiple_of(2) {
                x.section(Space, free - 12, 27);
            } else {
                x.section(Suspend, free - 12, 47);
            }
            x.section(Recall, 4, 70);
        } else {
            let theme = if free >= 72 { 16 } else { 8 };
            let mut budget = (free - theme) / 4;
            let route = voice % 4;
            let build = match route {
                0 => [Response, Rise, Crest, Suspend, Recall, Close],
                1 => [Rise, Space, Response, Suspend, Recall, Crest],
                2 => [Response, Suspend, Space, Rise, Crest, Recall],
                _ => [Rise, Crest, Response, Space, Recall, Close],
            };
            x.section(Theme, theme, 53);
            // Reserve the request and its eventual return even on a short disc.
            let mut sizes = [0u8; 6];
            let mut n = 0;
            for (i, role) in build.iter().enumerate() {
                if budget < 6 && *role == Response {
                    continue;
                }
                if budget < 5 && *role == if build.contains(&Close) { Close } else { Space } {
                    continue;
                }
                sizes[i] = 1;
                n += 1;
            }
            budget -= n;
            for j in 0..budget {
                let mut winner = 0;
                let mut best = 0;
                for i in 0..6 {
                    if sizes[i] == 0 {
                        continue;
                    }
                    let weight = match build[i] {
                        Rise | Response => 5,
                        Recall | Crest => 4,
                        Space => 3,
                        _ => 2,
                    };
                    let alternate = (voice as usize + 3 * j as usize + 5 * i) % 7;
                    let score = (weight * 32 + alternate * 3) / sizes[i] as usize;
                    if score > best {
                        winner = i;
                        best = score;
                    }
                }
                sizes[winner] += 1;
            }
            for (i, role) in build.into_iter().enumerate() {
                let level = match role {
                    Response => 61,
                    Rise => 79,
                    Crest => peak,
                    Suspend => 43,
                    Space => 24,
                    Recall => {
                        if route == 1 {
                            76
                        } else {
                            69
                        }
                    }
                    _ => 44,
                };
                x.section(role, sizes[i] * 4, level);
            }
            let extra = free - x.end();
            if extra > 0 {
                x.sections[x.used as usize - 1].end += extra;
            }
        }
        x.section(Mix, blend as u8, 38);
        x
    }
    pub fn same_form(&self, other: &Self) -> bool {
        self.used == other.used
            && self.sections[..self.used as usize]
                .iter()
                .zip(other.sections.iter())
                .all(|(a, b)| a.role == b.role && a.end == b.end)
    }
    // A manual cue shortens the outstanding map. Frozen views own their
    // old map and remain a faithful record of the previous intention.
    pub fn transition(&mut self, age: u32, bars: u32) {
        let cut = age
            .saturating_sub(self.enter as u32)
            .min(u32::from(u8::MAX) - bars) as u8;
        let mut k = 0;
        while k < self.used as usize && self.sections[k].end <= cut {
            k += 1;
        }
        if k > 0 && self.sections[k - 1].role == Role::Mix {
            k -= 1;
        }
        let prev = if k > 0 { self.sections[k - 1].end } else { 0 };
        if cut > prev && k < self.used as usize {
            let at = self.at(age - 1);
            self.sections[k].end = cut;
            self.sections[k].level = (100. * at.pressure).round() as u8;
            k += 1;
        }
        self.sections[k..].fill(Section::default());
        self.used = k as u8;
        self.section(Role::Mix, bars as u8, 38);
    }

    pub fn develop(entry: u8, blend: u8, lengths: [u8; 8]) -> Self {
        use Role::*;
        let mut map = Self::new(entry, 22);
        for ((role, level), length) in [
            (Theme, 38),
            (Response, 55),
            (Rise, 81),
            (Suspend, 28),
            (Crest, 92),
            (Space, 31),
            (Recall, 96),
            (Close, 52),
        ]
        .into_iter()
        .zip(lengths)
        {
            map.section(role, 8 * length, level);
        }
        map.section(Mix, blend, 38);
        map
    }
    pub fn neon(shape: usize) -> Self {
        use Role::*;
        let mut x = Self::new(0, 23);
        let turn = if shape == 1 { 8 } else { 4 };
        x.section(Theme, 4, 52);
        x.section(Rise, turn, 77);
        x.section(Crest, 12 - turn, if shape == 2 { 92 } else { 86 });
        x.section(Space, 12, 19);
        x.section(Suspend, 4, 42);
        x.section(Recall, 4, 67);
        x.section(Response, 8, if shape == 1 { 78 } else { 63 });
        x.section(Close, 4, 27);
        x
    }
    pub fn quiet(sleep: bool, late: bool, variation: u8) -> Self {
        use Role::*;
        let mut x = Self::new(0, if sleep { 27 } else { 32 });
        if sleep {
            let k = if late { 8 } else { 0 };
            x.section(Drift, 8, 32 - k);
            x.section(Theme, 8, 35 - k);
            x.section(Space, 8, 21 - k);
            x.section(Close, 8, 25 - k);
        } else {
            x.section(Theme, 8, 44);
            x.section(Response, 4, 53);
            if variation.is_multiple_of(2) {
                x.section(Rise, 4, 69);
                x.section(Space, 8, 25);
            } else {
                x.section(Space, 8, 24);
                x.section(Rise, 4, 61);
            }
            x.section(Recall, 4, 52);
            x.section(Close, 4, 28);
        }
        x
    }
    pub fn at(&self, age: u32) -> Moment {
        let at = age
            .saturating_sub(self.enter as u32)
            .min(u32::from(self.end().saturating_sub(1))) as u8;
        let mut start = 0;
        let mut from = self.initial as f32;
        for (index, s) in self.sections[..self.used as usize].iter().enumerate() {
            if at < s.end {
                let t = (f32::from(at - start) + 0.5) / f32::from(s.end - start);
                let smooth = t * t * (3. - 2. * t);
                return Moment {
                    role: s.role,
                    index: index as u8,
                    at,
                    offset: at - start,
                    left: s.end - at,
                    pressure: (from + (s.level as f32 - from) * smooth) * 0.01,
                };
            }
            from = s.level as f32;
            start = s.end;
        }
        unreachable!("every passage has a destination")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planned_movements_reach_their_returns_and_shorten_at_a_manual_cue() {
        use Role::*;
        let mut variants = std::collections::BTreeSet::new();
        for span in [32, 48, 64, 96, 128] {
            for blend in [4, 8, 16] {
                for entry in [0, blend] {
                    for voice in 0..32 {
                        let m = Movement::pulse(span, blend, entry, voice);
                        assert_eq!(m.end() as u32, span);
                        let mut roles = Vec::new();
                        for t in 0..span {
                            let v = m.at(entry + t);
                            assert_eq!(v.at as u32, t);
                            if v.offset == 0 {
                                roles.push((v.role as u8, t));
                            }
                            assert_eq!(v.index as usize + 1, roles.len());
                            assert_eq!(v.role == Mix, t >= span - blend);
                            assert!((0.10..=1.).contains(&v.pressure));
                            if t <= span - blend {
                                let mut cut = m;
                                cut.transition(entry + t, 8);
                                assert_eq!(cut.end(), (t + 8) as u8);
                                assert_eq!(cut.at(entry + t).role, Mix);
                                assert_eq!(cut.at(entry + t).left, 8);
                                if t > 0 {
                                    assert_eq!(
                                        cut.at(entry + t - 1).role,
                                        m.at(entry + t - 1).role
                                    );
                                }
                            }
                        }
                        for r in [Theme, Crest, Recall, Mix] {
                            assert!(roles.iter().any(|(k, _)| *k == r as u8))
                        }
                        variants.insert(roles);
                    }
                }
            }
        }
        println!("{} distinct sections and bar boundaries", variants.len());
        assert!(variants.len() > 40);
    }
}
