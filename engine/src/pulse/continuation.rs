//! Match the played intervals to the steps left by the rhythm section.
use super::{Method, Pulse, Style, Track, refrain::Edit};
use crate::{
    line::{Start, plan},
    movement::Role,
    trace::Rank,
};

impl Pulse {
    // Fit an unwritten continuation to notes that actually sounded. Prefer
    // the same place in the two-bar metre. A one-note pickup followed by a
    // sung line has a different ending from a one-chord vamp.
    pub(super) fn thread(&self, tr: Track, at: u8) -> Option<Rank> {
        use crate::{decision::Rule, harmony::distance};
        let head = &self.refrain;
        let last = tr.subject.sung[0];
        if self.next.is_some()
            || self.history != 0
            || head.edit != Edit::Free
            || head.source == 0
            || head.source >= tr.moment.at
            || last == 0
            || tr.deep_turn().is_some()
            || self.form.response.is_some_and(|a| a.at == at)
        {
            return None;
        }
        let played = head.melody();
        let cycle = (tr.moment.at + 1 - head.source) % 2;
        let first = self.sequence.harmony.trailing_zeros() == u32::from(at);
        let close = tr.style == Style::Deep
            && head.single_pickup()
            && first
            && tr.age % 4 == 2
            && tr.line() == super::arrangement::Line::Hold;
        let (source, note) = if close {
            let end = head.tail.iter().rposition(|&n| n != 0)?;
            (end + 17, head.tail[end])
        } else {
            let (part, offset) = if cycle == 1 && head.tail.iter().any(|&p| p != 0) {
                (head.tail, 17)
            } else {
                (played, 1)
            };
            let equal = part[usize::from(at)] != 0;
            if !equal && !first {
                return None;
            }
            // Leave space for the characteristic variations of a riff.
            // A strong head or a held chord keeps the thread. A passing
            // note needs both of its endpoints to remain free.
            if self.sequence.harmony.count_ones() > 2 && !first
                || tr.style == Style::Minimal && !equal
                || tr.style == Style::Dub && !first
            {
                return None;
            }
            let idx = part
                .iter()
                .enumerate()
                .filter(|(_, p)| **p != 0)
                .min_by_key(|(i, _)| i.abs_diff(usize::from(at)))?
                .0;
            (idx + offset, part[idx])
        };
        let bass = self.sequence.bass;
        // Plan against the sounding bass or the first pulse under this
        // key. A later pickup never dictates the preceding chord.
        let low = (bass & (((1u32 << (at + 1)) - 1) as u16))
            .checked_ilog2()
            .or_else(|| {
                (bass.trailing_zeros() <= u32::from(at) + 3).then(|| bass.trailing_zeros())
            });
        let pedal = low.map_or(0, |i| self.low_line[i as usize].pitch);
        let order = (tr.written & ((1 << at) - 1)).count_ones() as usize;
        let goal = tr.subject.target(&tr, order).0;
        let home = i32::from(note);
        let weight = if close || at == (source - 1) as u8 % 16 {
            7
        } else {
            4
        };
        let range = if tr.style == Style::Minimal {
            47..=70
        } else {
            52..=76
        };
        let mut rank = Rank::search(Rule::Thread, range, goal, last).select(
            self.chord,
            Default::default(),
            |p| {
                let jump = (p - last).abs();
                let low_cost = if pedal == 0 {
                    0
                } else {
                    match distance(p, pedal) {
                        1 | 6 => 24,
                        2 => 5,
                        _ => 0,
                    }
                };
                weight * (p - home).abs()
                    + 2 * (p - goal).abs()
                    + 2 * jump
                    + 7 * (jump - 4).max(0)
                    + low_cost
            },
        );
        rank.borrowed = source as f32;
        rank.original = home as f32;
        rank.weight = weight as f32;
        rank.landing = pedal as f32;
        Some(rank)
    }

    // The conductor has already decided *where* each instrument plays.
    // Borrow intervals only where that performance offers room for them.
    pub(super) fn continuation(&self, tr: Track) -> Option<[Rank; 16]> {
        let r = &self.refrain;
        let m = tr.moment;
        let method = tr.subject.method;
        let mut grid = self.sequence.harmony;
        if self.next.is_some() || r.edit != Edit::Free || r.mask == 0 || grid == 0 {
            return None;
        }
        let same_pickup = tr.style == Style::Deep
            && r.returning
            && m.role == Role::Recall
            && r.mask.count_ones() == 1
            && tr.subject.sung[0] == i32::from(r.melody()[r.mask.trailing_zeros() as usize])
            && grid == r.tail_mask()
            && self.form.response.is_none();
        if (r.completing || same_pickup) && self.history == 0 {
            let mut voice = plan(
                self.chord,
                52..=76,
                tr.subject.sung[0],
                Start::Pivot {
                    original: i32::from(r.melody()[r.mask.trailing_zeros() as usize]),
                    reflect: false,
                },
                r.tail,
                Default::default(),
            );
            for (at, rank) in voice.iter_mut().enumerate() {
                if r.tail[at] > 0 {
                    rank.borrowed = (at + 17) as f32;
                }
            }
            return Some(voice);
        }
        // Borrow a fragment at an existing attack. Preserve the response
        // that distinguishes a repeated opening from its earlier version.
        if self.history == 0
            && m.at >= 4
            && tr.age.is_multiple_of(4)
            && matches!(
                m.role,
                Role::Theme | Role::Rise | Role::Close | Role::Crest | Role::Response
            )
            && self.form.response.is_none()
            && grid.count_ones() <= 2
            && let Some(path) = self.fragment(tr, grid)
        {
            return Some(path);
        }
        if m.at < 8 || tr.style == Style::Dub || method == Method::Pedal {
            return None;
        }
        if let Some(reply) = self.form.response {
            // A terminal echo takes its pitch from the resolved line. It
            // can stay outside the path. Never look through a live reply.
            if tr.style != Style::Minimal || reply.at as u32 != grid.ilog2() {
                return None;
            }
            grid &= !(1 << reply.at);
        }
        // A single-line instrument may answer the *played* motif as a
        // whole. Never displace a handover, a rest or a written return.
        if tr.style == Style::Minimal {
            if grid.count_ones() >= 2 && matches!(m.role, Role::Response | Role::Rise | Role::Crest)
            {
                return self.minimal_line(tr, grid);
            }
            if self.form.response.is_some() || method != Method::Riff {
                return None;
            }
        }
        let home = r.melody()[15 - r.mask.leading_zeros() as usize] as i32;
        let (prev, reflect) = match m.role {
            Role::Recall if r.returning && m.offset == 1 => (tr.subject.sung[0], false),
            Role::Response
                if m.offset == 0
                    && grid.count_ones() >= 2
                    && matches!(method, Method::Arch | Method::Period) =>
            {
                // Keep the locally composed first note as a pivot.
                let s = grid.trailing_zeros() as u8;
                grid &= grid - 1;
                (
                    tr.subject.line(&tr, s, self.chord).note(),
                    method == Method::Arch,
                )
            }
            _ => return None,
        };
        let mut mapped = [0; 16];
        let mut last = home;
        let mut moves = false;
        for n in r.tail.into_iter().filter(|&p| p != 0) {
            if grid == 0 {
                break;
            }
            let step = grid.trailing_zeros() as usize;
            grid &= grid - 1;
            mapped[step] = n;
            moves |= i32::from(n) != last;
            last = i32::from(n);
        }
        if !moves || grid != 0 {
            return None;
        }
        // Estimate the next written point without playing it or advancing
        // another deck. It is a target, never part of performed history.
        let mut following = tr;
        following.subject.sung = [0; 2];
        following.age += 1;
        following.moment = following.map.at(following.age);
        let step = 0;
        let landing = following
            .subject
            .line(&following, step, following.harmonic())
            .note();
        Some(plan(
            self.chord,
            if tr.style == Style::Minimal {
                47..=70
            } else {
                52..=76
            },
            prev,
            Start::Pivot {
                original: home,
                reflect,
            },
            mapped,
            crate::line::Ending {
                target: landing,
                hold: 0,
            },
        ))
    }

    fn fragment(&self, tr: Track, mut grid: u16) -> Option<[Rank; 16]> {
        let mut source = self.refrain.mask;
        if source.count_ones() < grid.count_ones() || tr.subject.sung[0] == 0 {
            return None;
        }
        let original = self.refrain.melody();
        // Use the two ends of the cell, or its shared note. Return to
        // the beginning as the density opens, to the tail as it recedes.
        let mut goals = [0; 16];
        let mut from = [0; 16];
        let closing = matches!(tr.moment.role, Role::Close | Role::Response);
        while grid != 0 {
            let step = grid.trailing_zeros() as usize;
            grid &= grid - 1;
            let index = if (grid == 0) ^ closing {
                source.ilog2() as usize
            } else {
                source.trailing_zeros() as usize
            };
            source &= !(1 << index);
            goals[step] = original[index];
            from[step] = index + 1;
        }
        let mut phrase = plan(
            self.chord,
            if tr.style == Style::Minimal {
                47..=70
            } else {
                48..=76
            },
            tr.subject.sung[0],
            Start::Voice,
            goals,
            Default::default(),
        );
        for (r, at) in phrase.iter_mut().zip(from) {
            r.borrowed = at as f32;
        }
        Some(phrase)
    }

    fn minimal_line(&self, tr: Track, mut grid: u16) -> Option<[Rank; 16]> {
        let mut targets = [0; 16];
        let mut steps = [0; 16];
        let count = grid.count_ones() as usize;
        let m = tr.moment;
        let answering = m.role == Role::Response && (m.offset == 0 || m.offset == 2);
        if answering {
            // Keep the attack spacing of the new bar. Reverse the arch,
            // rotate the riff, or let the higher hand lead the dialogue.
            let mut tones = [(0u8, 0u8); 16];
            let mut n = 0;
            for (i, p) in self
                .refrain
                .melody()
                .into_iter()
                .chain(self.refrain.tail)
                .enumerate()
            {
                if p != 0 {
                    tones[n] = (p, i as u8 + 1);
                    n += 1;
                    if n == count {
                        break;
                    }
                }
            }
            if n < count || tones[..n].iter().all(|t| t.0 == tones[0].0) {
                return None;
            }
            let part = &mut tones[..n];
            match tr.subject.method {
                Method::Riff => part.rotate_left(if m.offset == 0 { 1 } else { n - 1 }),
                Method::Arch if m.offset == 2 => part.rotate_left(1),
                Method::Period if m.offset == 2 => {}
                _ => part.reverse(),
            }
            for &(pitch, at) in part.iter() {
                let idx = grid.trailing_zeros() as usize;
                grid &= grid - 1;
                targets[idx] = pitch;
                steps[idx] = at;
            }
        } else {
            // A rise should develop the written material without a
            // register jump when the middle interval is inverted.
            for _ in 0..count {
                let idx = grid.trailing_zeros();
                grid &= grid - 1;
                let ordinal = (tr.written & ((1 << idx) - 1)).count_ones() as usize;
                targets[idx as usize] = tr.subject.target(&tr, ordinal).0 as u8;
            }
        }
        let mut path = plan(
            self.chord,
            47..=70,
            tr.subject.sung[0],
            Start::Voice,
            targets,
            Default::default(),
        );
        for (rank, at) in path.iter_mut().zip(steps) {
            rank.borrowed = at as f32;
        }
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_performed_motif_anchors_both_the_reply_and_the_return() {
        use crate::score::{Mix, Score};
        let (mut rng, key) = Score::opening(601896714);
        let list = super::super::Playlist {
            bars: 48,
            blend: 16,
            count: 4,
            route: 65764,
        };
        let mut pulse = Pulse::new(rng.next(), key, list);
        let m = Mix {
            pulse: 1.,
            light: 0.54,
            energy: 0.60,
            depth: 0.82,
            space: 0.56,
            variety: 0.70,
            bpm: 118.,
            ..Default::default()
        };
        let mut bars = Vec::new();
        for _ in 0..26 {
            pulse.start_bar(m, list);
            let mut events = Vec::new();
            for step in 0..16 {
                if let Some(note) = pulse.step(step, m).keys {
                    events.push((step, note.top().pitch, note.ranks[0].kind as u8));
                }
            }
            bars.push(events);
        }
        assert_eq!(bars[0], [(10, 67, 4)]);
        assert_eq!(bars[1], [(3, 65, 4), (12, 62, 4)]);
        assert_eq!(bars[16], [(2, 65, 4), (7, 69, 12), (10, 72, 12)]);
        assert_eq!(bars[24], [(10, 65, 9)]);
        assert_eq!(bars[25], [(3, 62, 11), (12, 60, 11)]);
    }
}
