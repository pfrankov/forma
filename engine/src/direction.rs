//! Conduct an entire phrase before assigning any of its individual notes.
//! Fixed dramatic boundaries outrank weighting. In open passages the mode,
//! the energy arc and the previous two decisions constrain a bounded draw.
//! This is a hand-written musical policy. It does not learn from recordings.
use crate::{score::Mix, synth::Random, trace::Header};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Action {
    #[default]
    State = 1,
    Answer,
    Lift,
    Space,
    Return,
}
use Action::*;
const ACTIONS: [Action; 5] = [State, Answer, Lift, Space, Return];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Place {
    #[default]
    Opening = 1,
    Develop,
    Contrast,
    Reprise,
    Close,
    Transition,
    Carry,
}
use Place::*;
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub action: Action,
    place: Place,
    previous: u8,
    older: u8,
    before: u8,
    energy: u8,
    variety: u8,
    banned: u8,
    weights: [u8; 5],
    ticket: u16,
    quiet: bool,
    late: bool,
}
impl Decision {
    pub fn record(self, h: &mut Header) {
        h.path_place = self.place as u8 as f32;
        h.path_action = self.action as u8 as f32;
        h.path_last = self.previous as f32;
        h.path_older = self.older as f32;
        h.path_before = self.before as f32;
        h.path_energy = self.energy as f32;
        h.path_variety = self.variety as f32;
        h.path_blocked = self.banned as f32;
        h.path_draw = self.ticket as f32;
        h.path_still = self.quiet as u8 as f32;
        h.path_late = self.late as u8 as f32;
        [
            h.path_theme,
            h.path_answer,
            h.path_lift,
            h.path_space,
            h.path_return,
        ] = self.weights.map(f32::from);
    }
    pub fn dynamics(self) -> f32 {
        match self.action {
            State => 1.,
            Answer => 0.97,
            Lift => 1.13,
            Space => 0.77,
            Return => 0.93,
        }
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Tree {
    older: u8,
    last: u8,
}
impl Tree {
    pub fn choose(&mut self, place: Place, m: Mix, r: &mut Random) -> Decision {
        let quiet = m.sleep > 0.5;
        let late = quiet && m.settled > 0.5;
        let previous = self.last;
        let mut result = Decision {
            place,
            previous,
            older: self.older,
            quiet,
            late,
            ..Default::default()
        };
        result.action = match place {
            Opening => State,
            Reprise => Return,
            Transition => Space,
            Develop | Contrast | Close | Carry => {
                let e = (m.energy.clamp(0., 1.) * 8.).round() as u8;
                let v = (m.variety.clamp(0., 1.) * 8.).round() as u8;
                result.energy = e;
                result.variety = v;
                let mut w = match place {
                    Develop => [15 - v, 13 + v, 3 + e + v, 11 - e, 5],
                    Contrast => [6, 10 + v, 5 + 2 * e, 19 - e, 4],
                    Close => [0, 8, 0, 9, 20],
                    Carry => [18, 7 + v, 0, 0, 10],
                    _ => unreachable!(),
                };
                // Even at the start of sleep there is no new high-energy
                // crest. Later, prefer slow articulation over a new answer.
                if quiet {
                    w[2] = 0;
                    w[3] += if late { 15 } else { 4 };
                    if late {
                        w[1] = 0;
                    }
                }
                if let Some(k) = previous.checked_sub(1) {
                    let i = k as usize;
                    result.before = w[i];
                    if self.older == previous || matches!(ACTIONS[i], Lift | Space) {
                        if w[i] != 0 {
                            result.banned = 1 << i;
                        }
                        w[i] = 0;
                    } else {
                        w[i] /= 3;
                    }
                }
                // Choose once for the entire phrase; note and sample RNGs
                // remain independent of the number of branches in this tree.
                let total: u32 = w.into_iter().map(u32::from).sum();
                debug_assert!(total > 0);
                let ticket = ((r.next() as u64 * total as u64) >> 32) as u16 + 1;
                result.weights = w;
                result.ticket = ticket;
                let mut cumulative = 0;
                let k = w
                    .iter()
                    .position(|&weight| {
                        cumulative += u16::from(weight);
                        cumulative >= ticket
                    })
                    .unwrap();
                ACTIONS[k]
            }
        };
        self.older = previous;
        self.last = result.action as u8;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_tickets_recover_the_real_branch_and_constraints_win_over_chance() {
        for sleep in [0., 1.] {
            for settled in [0., 1.] {
                let mut t = Tree::default();
                let mut r = Random::new(37127);
                let mut seen = [0; 5];
                for i in 0..20000 {
                    let mix = Mix {
                        sleep,
                        settled,
                        energy: r.unit(),
                        variety: r.unit(),
                        ..Default::default()
                    };
                    let place = [
                        Opening, Develop, Contrast, Develop, Carry, Close, Transition, Reprise,
                    ][i % 8];
                    let d = t.choose(place, mix, &mut r);
                    let mut slot = Header::default();
                    d.record(&mut slot);
                    assert_eq!(slot.path_action as u8, d.action as u8);
                    if d.ticket == 0 {
                        assert!(matches!(
                            (place, d.action),
                            (Opening, State) | (Transition, Space) | (Reprise, Return)
                        ));
                    } else {
                        let k = d.action as usize - 1;
                        let before: u16 = d.weights[..k].iter().copied().map(u16::from).sum();
                        assert!(before < d.ticket && d.ticket <= before + u16::from(d.weights[k]));
                        assert_eq!(d.banned & (1 << k), 0);
                        if sleep > 0. {
                            assert_ne!(d.action, Lift);
                        }
                        if d.late {
                            assert_ne!(d.action, Answer);
                        }
                        if matches!(d.action, Space | Lift) {
                            assert_ne!(d.action as u8, d.previous);
                        }
                        seen[k] += 1;
                    }
                }
                assert!(seen[0] > 0 && seen[3] > 0 && seen[4] > 0);
                assert_eq!(seen[1] > 0, sleep == 0. || settled == 0.);
                assert_eq!(seen[2] > 0, sleep == 0.);
            }
        }
    }
}
