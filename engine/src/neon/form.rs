//! Sixteen measures per movement. Select four intentions before sounding
//! the first chord, so harmony, solo, dynamics and figures follow one plan.
use crate::{
    arpeggio::{Gesture::*, Window},
    direction::{Action, Decision, Place, Tree},
    harmony::{Chord, bit},
    score::Mix,
    synth::Random,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Opening,
    Distance,
    Return,
}
impl Act {
    pub fn at(bars: u32) -> Self {
        [Self::Opening, Self::Distance, Self::Return][(bars / 16 % 3) as usize]
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Solo {
    pub target: i32,
    pub value: crate::rhythm::Value,
    pub gate: f32,
    pub touch: f32,
    pub delay: f32,
}
#[derive(Clone)]
pub struct Form {
    theme: [i32; 3],
    pub(super) contour: usize,
    pub(super) entry: usize,
    route: usize,
    wait: u8,
    order: usize,
    reverse: bool,
    pub(super) arch: usize,
    ending: i32,
    pub(super) rhythm: usize,
    feel: [f32; 6],
    pub colour: usize,
    path: [Decision; 4],
}
impl Form {
    pub fn write(r: &mut Random) -> Self {
        Self {
            theme: [0; 3],
            entry: 0,
            contour: (r.next() % 6) as usize,
            route: (r.next() % 8) as usize,
            wait: r.choose(&[0, 1, 2, 3]),
            order: (r.next() % 4) as usize,
            reverse: r.next() & 1 == 0,
            arch: (r.next() % 3) as usize,
            ending: r.choose(&[-2, -4, -5]),
            rhythm: (r.next() % 5) as usize,
            colour: (r.next() % 3) as usize,
            path: [Decision::default(); 4],
            feel: std::array::from_fn(|_| r.unit()),
        }
    }
    pub fn next(&mut self, r: &mut Random) {
        let (old, order, palette, cell) = (self.route, self.order, self.colour, self.rhythm);
        let entry = (self.entry + 1 + self.contour % 3) % 4;
        *self = Self::write(r);
        self.entry = entry;
        if self.route == old {
            self.route = (old + 1 + r.next() as usize % 7) % 8;
        }
        if self.order == order {
            self.order = (order + 1 + r.next() as usize % 3) % 4;
        }
        if self.colour == palette {
            self.colour = (palette + 1 + r.next() as usize % 2) % 3;
        }
        if self.rhythm == cell {
            self.rhythm = (cell + 1 + r.next() as usize % 4) % 5;
        }
    }
    pub fn plan(
        &mut self,
        key: i32,
        act: Act,
        tree: &mut Tree,
        m: Mix,
        r: &mut Random,
        endpoint: i32,
    ) {
        use Place::*;
        self.path = match act {
            Act::Opening => [Opening, Develop, Develop, Close],
            Act::Distance => [Contrast, Develop, Contrast, Close],
            Act::Return => [Reprise, Develop, Contrast, Close],
        }
        .map(|place| tree.choose(place, m, r));
        if act == Act::Opening {
            self.theme = self.question(key, endpoint);
        }
    }
    pub(super) fn head(&self) -> i32 {
        self.theme[0]
    }
    pub fn direction(&self, bar: u32) -> Decision {
        self.path[(bar / 4) as usize]
    }
    fn question(&self, key: i32, endpoint: i32) -> [i32; 3] {
        // Compose the interval *on the actual first two harmonies*. The
        // first two pitches belong to one chord, the landing to the next.
        // Distinct notes prevent a contour collapsing after transposition.
        let head = self.harmony(key, 0, Act::Opening);
        let answer = self.harmony(key, 2, Act::Opening);
        let [centre, rise, turn] = [
            [66, 5, -3],
            [70, -4, 6],
            [67, 3, 3],
            [72, -5, 3],
            [64, 7, -5],
            [69, 4, -7],
        ][self.contour];
        // The bright solo sits above the chord's upper middle. The
        // rounder registration stays within it on the same harmony.
        let centre = centre + [4, -2, 1][self.colour];
        let mut result = [0; 3];
        let mut best = i32::MAX;
        for a in (60i32..=75).filter(|&p| head.contains(p)) {
            for b in (60i32..=77).filter(|&p| head.contains(p) && (2..=7).contains(&(a - p).abs()))
            {
                for c in (58i32..=78)
                    .filter(|&p| answer.contains(p) && p != a && (2..=7).contains(&(b - p).abs()))
                {
                    // Only the new cycle borrows a register from the
                    // previous cadence. Returning A' uses that same question.
                    let approach = if endpoint == 0 {
                        0
                    } else {
                        15 * ((a - endpoint).abs() - 5).max(0)
                    };
                    let cost = approach
                        + (a - centre).abs() * [5, 3, 3][self.colour]
                        + (b - a - rise).abs() * 5
                        + (c - b - turn).abs() * 4;
                    if cost < best {
                        best = cost;
                        result = [a, b, c];
                    }
                }
            }
        }
        debug_assert_ne!(result[0], 0);
        result
    }
    pub fn harmony(&self, key: i32, bar: u32, act: Act) -> Chord {
        const ROUTES: [[usize; 8]; 8] = [
            [5, 5, 3, 1, 5, 0, 3, 5],
            [5, 3, 5, 4, 1, 3, 4, 5],
            [5, 0, 3, 5, 1, 1, 3, 5],
            [5, 1, 3, 0, 5, 3, 4, 5],
            [5, 3, 0, 0, 1, 4, 5, 5],
            [5, 0, 1, 3, 3, 5, 4, 5],
            [5, 1, 5, 5, 3, 0, 1, 5],
            [5, 5, 0, 3, 1, 3, 0, 5],
        ];
        let part = (bar / 2) as usize;
        let route = match act {
            Act::Opening => self.route,
            Act::Distance => (self.route + 2 + self.arch) % ROUTES.len(),
            Act::Return if (2..=5).contains(&part) => (self.route + 1) % ROUTES.len(),
            Act::Return => self.route,
        };
        let mut degree = ROUTES[route][part];
        // The question is voiced over this opening chord in both A and A′.
        // The remote act keeps its own route.
        if part == 0 && act != Act::Distance {
            degree = [5, 3, 1, 5][self.entry];
        }
        if (2..=5).contains(&part) {
            degree = match self.direction(bar).action {
                Action::Space if part % 2 == 1 => ROUTES[route][part - 1],
                Action::Lift if part % 2 == 1 => [3, 4, 0, 1][self.order],
                Action::Answer if part.is_multiple_of(2) => {
                    ROUTES[(route + 3) % ROUTES.len()][part]
                }
                _ => degree,
            };
        }
        let mut c = Chord::new(key, degree, true);
        match degree {
            5 => c.color = key + 11,
            3 => c.color = key + 4,
            4 => c.guide = key + 12,
            _ => {}
        }
        c.mask = c.anchors().into_iter().fold(0, |mask, n| mask | bit(n));
        c
    }
    pub fn pressure(&self, bar: u32, act: Act) -> f32 {
        let row = (self.arch + act as usize) % 3;
        let h = [
            [0.41, 0.54, 0.76, 0.28, 0.62, 0.85, 0.49, 0.23],
            [0.38, 0.61, 0.41, 0.70, 0.24, 0.66, 0.81, 0.36],
            [0.28, 0.43, 0.64, 0.81, 0.68, 0.50, 0.23, 0.38],
        ][row][(bar / 2) as usize];
        let pressure = if act == Act::Distance && bar < 12 {
            0.08 + h * 0.51
        } else {
            h
        };
        pressure * self.direction(bar).dynamics()
    }
    pub fn figure(&self, bar: u32, act: Act) -> Option<Window> {
        // Some statements grow out of the arpeggiator. Keep the same
        // touch and pattern through the first question. Clear its attacks
        // ahead of the solo line with the usual two-hand reservation.
        if act == Act::Opening && bar < 3 && matches!(self.entry, 1 | 3) {
            return Some(Window {
                shape: if self.entry == 1 { Call } else { Farewell },
                shift: if self.entry == 1 {
                    self.order as u32
                } else {
                    2
                },
                weight: if self.entry == 1 {
                    [0.59, 0.42, 0.46][bar as usize]
                } else {
                    [0.47, 0.37, 0.40][bar as usize]
                },
                reverse: self.reverse,
            });
        }
        if act == Act::Distance || !(3..=13).contains(&bar) {
            return None;
        }
        let weights = [
            0.48, 0.64, 0.47, 0.68, 0.69, 0.58, 0.51, 0.46, 0.47, 0.49, 0.33,
        ];
        let d = self.direction(bar);
        let shape = match (bar, d.action) {
            (3, ..) => Call,
            (13, ..) => Farewell,
            (_, Action::Lift) if bar % 2 == 1 => Rise,
            (_, Action::Answer) if bar.is_multiple_of(2) => Answer,
            (4..=5, _) => Call,
            (6 | 7, _) if self.order % 2 == 1 => Rise,
            (6..=10, _) => Answer,
            _ => Call,
        };
        let displacement = match d.action {
            Action::Lift => 1,
            Action::Space => 3,
            Action::Answer => [0, 2, 3, 5][self.order],
            _ => 0,
        };
        Some(Window {
            shape,
            reverse: self.reverse ^ (act == Act::Return && bar >= 7) ^ (d.action == Action::Answer),
            weight: weights[bar as usize - 3]
                * if act == Act::Return { 0.91 } else { 1. }
                * d.dynamics(),
            shift: if bar == 3 {
                0
            } else {
                displacement + if bar % 4 == 3 { self.order as u32 } else { 0 }
            },
        })
    }
    fn question_steps(&self) -> [usize; 2] {
        [[2, 6], [0, 4], [2, 9], [1, 8], [0, 7]][self.rhythm]
    }

    pub(super) fn melody(&self, bar: u32, act: Act, key: i32) -> [Option<Solo>; 16] {
        let [a, b, c] = self.theme;
        let d = self.direction(bar);
        let reprise = act == Act::Return;
        let delta = if reprise && bar >= 4 {
            3 - self.wait
        } else {
            self.wait
        };
        use crate::rhythm::{Art, Value};
        let mut phrase: [Option<Solo>; 16] = [None; 16];
        let mut play = |i: usize, target: i32, units: u8, touch: f32| {
            // A single breath before the fourth beat, once in the
            // movement. The opening question keeps all its exact rests.
            let broad = (units as f32 * 0.125).min(1.);
            let touch_at = self.feel[(i * 3 + bar as usize) % self.feel.len()];
            let normal = i + delta as usize;
            let ahead = act != Act::Distance
                && d.action != Action::Space
                && i == 10
                && bar == if self.order.is_multiple_of(2) { 5 } else { 10 }
                && phrase[10..12].iter().all(Option::is_none);
            let at = if ahead { normal.min(11) } else { normal };
            let kind = if units >= 16 { Art::Landing } else { Art::Line };
            let value = if ahead {
                Value::sync(at as u8, units)
            } else {
                Value::new(units, kind)
            };
            let press = if ahead { 1.09 } else { 1. };
            let gate = if ahead {
                0.96
            } else {
                [0.94, 1., 0.98][self.colour]
            };
            debug_assert!(phrase[at].is_none());
            phrase[at] = Some(Solo {
                delay: 0.006 + 0.011 * (1. - touch) + (0.022 + 0.054 * broad) * touch_at,
                target,
                value,
                gate,
                touch: (touch * d.dynamics() * press).min(1.),
            });
        };
        let long = d.action == Action::Space;
        if act == Act::Distance {
            if bar != 13 {
                return phrase;
            }
            play(3, c, 16, 0.39);
            play(
                10,
                if a + self.ending == c {
                    b
                } else {
                    a + self.ending
                },
                24,
                0.31,
            );
        } else {
            let lift = if d.action == Action::Lift { 3 } else { 0 };
            match bar {
                1 => {
                    // A pressure swell replaces the little repeated
                    // attacks on the same pitch. Keep both ends and
                    // all the breathing room before the landing.
                    let [i, k] = self.question_steps();
                    play(i, a, 2 * (k - i) as u8, 0.61);
                    play(k, b, [16, 16, 14, 12, 16][self.rhythm], 0.74);
                }
                2 => play([2, 4, 7, 0, 5][self.rhythm], c, 18, 0.43),
                5 => {
                    let pitch = if reprise || d.action == Action::Answer {
                        c
                    } else {
                        b
                    };
                    let i = [1, 4, 2, 0][self.order];
                    let breath = !long && !self.reverse && pitch != a;
                    play(i, pitch, if breath { 6 } else { 12 }, 0.66);
                    if breath {
                        play(i + 3, a, 8, 0.49);
                    }
                    play(10, if reprise { b } else { a + lift }, 16, 0.61);
                }
                6 if !long && self.order % 2 == 1 => play(4, c, 16, 0.38),
                8 if !reprise || self.order == 3 => play(6, a - 3, 24, 0.32),
                9 if d.action == Action::Lift => play(7, b, 8, 0.48),
                10 => {
                    let i = [0, 1, 3, 2, 4][self.rhythm];
                    play(i, a, if long { 12 } else { 6 }, 0.61);
                    if !long {
                        play(i + 3, b, 10, 0.73);
                    }
                    play(10, if reprise { c + 2 } else { b + 2 + lift }, 16, 0.84);
                }
                11 => play(9, a, 12, 0.44),
                13 if reprise
                    && c > a
                    && (1..=5).contains(&(b - a))
                    && self.harmony(key, bar, act).contains(a)
                    && self.harmony(key, bar + 1, act).contains(a) =>
                {
                    let [start, second] = self.question_steps();
                    // Reply with the opening interval in reverse. Give a
                    // downbeat or late second note one extra sixteenth.
                    let gap = second - start + usize::from(start == 0 || second == 9);
                    let end = 10 - usize::from(self.reverse);
                    play(end - gap, b, (gap * 2).min(12) as u8, 0.49);
                    play(end, a, 24, 0.35);
                }
                13 => {
                    play(3, c, 12, 0.49);
                    play(
                        10,
                        if reprise {
                            a
                        } else if (a + self.ending - c).abs() < 2 {
                            b
                        } else {
                            a + self.ending
                        },
                        24,
                        0.35,
                    );
                }
                _ => {}
            }
        }
        phrase
    }
}
