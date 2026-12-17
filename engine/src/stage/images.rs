//! Early reflections from a rectangular room. Each player has two fixed
//! microphone perspectives. Crossfading the responses changes focus without
//! reading a moving delay line (and therefore without bending the pitch).
use super::COUNT;
use crate::synth::{Frame, pole};

const C: f32 = 343.;
const SIDES: usize = 6;
const EAR: f32 = 0.091;
const HEIGHT: f32 = 1.32;

// x from centre, microphone-to-source y at each focus, source height (metres).
const PLACES: [[f32; 4]; COUNT] = [
    [0., 1.54, 6.22, 0.77], // bass
    [-0.17, 1.87, 6.03, 0.94],
    [-1.32, 1.63, 6.48, 0.93],
    [0.71, 1.94, 6.21, 1.07],
    [1.86, 2.15, 6.64, 0.88],
    [0.26, 2.82, 7.04, 1.28],
    [-1.17, 2.31, 6.74, 1.54],
    [0.53, 2.59, 7.14, 1.91],
];

#[derive(Clone, Copy)]
struct Spot(f32, f32, f32);
impl Spot {
    fn distance(self, ear: f32) -> f32 {
        ((self.0 - ear).powi(2) + self.1 * self.1 + (self.2 - HEIGHT).powi(2)).sqrt()
    }
    // Image sources for side walls, the hard wall beyond the players,
    // the treated wall behind the listener, the rug and the ceiling.
    fn mirrors(self) -> [(Spot, f32); SIDES] {
        let Spot(x, y, z) = self;
        [
            (Spot(-11.0 - x, y, z), 0.34),
            (Spot(11.0 - x, y, z), 0.32),
            (Spot(x, 17.4 - y, z), 0.87),
            (Spot(x, -6.6 - y, z), 0.19),
            (Spot(x, y, -z), 0.062),
            (Spot(x, y, 9.4 - z), 0.21),
        ]
    }
}

#[derive(Clone, Copy)]
struct Ray {
    lag: [usize; 2],
    gain: Frame,
    lateral: f32,
    treble: Frame,
}
struct Perspective {
    rays: [Ray; SIDES],
}
impl Perspective {
    fn new(rate: f32, from: Spot) -> Self {
        let direct = from.distance(0.);
        let mirrors = from.mirrors();
        // Lateral panels, plaster, curtains, rug and ceiling have
        // different losses. The opposite ear hears a softer edge.
        let mut rays = std::array::from_fn(|i| {
            let (point, material) = mirrors[i];
            let path = [-EAR, EAR].map(|ear| point.distance(ear));
            let side = point.0 / point.distance(0.);
            let edge = [0.86, 0.82, 1.04, 0.43, 0.26, 0.91][i];
            Ray {
                lateral: -side * 0.84,
                treble: [edge * (1. - 0.24 * side), edge * (1. + 0.24 * side)],
                lag: path.map(|d| ((d - direct) * rate / C).round().max(1.) as usize),
                gain: [
                    (1. - 0.57 * side) * material / path[0],
                    (1. + 0.57 * side) * material / path[1],
                ],
            }
        });
        // Keep the total reflected energy independent of the placement.
        // Strip sets the desired direct-to-reverberant ratio separately.
        let norm =
            0.47 / (0.5 * rays.iter().flat_map(|r| r.gain).map(|v| v * v).sum::<f32>()).sqrt();
        for ray in &mut rays {
            ray.gain = ray.gain.map(|g| g * norm);
        }
        Self { rays }
    }
    #[inline(always)]
    fn read(&self, line: &[[f32; 3]], head: usize, mask: usize) -> Frame {
        let mut out = [0.; 2];
        for ray in &self.rays {
            for (i, sample) in out.iter_mut().enumerate() {
                let [body, edge, side] = line[head.wrapping_sub(ray.lag[i]) & mask];
                *sample += ray.gain[i] * (body + edge * ray.treble[i] + side * ray.lateral);
            }
        }
        out
    }
}

pub(super) struct Images {
    front: Perspective,
    back: Perspective,
    line: Box<[[f32; 3]]>,
    pos: usize,
    mask: usize,
    wall: f32,
    near: Frame,
    air: f32,
    filter: f32,
}
impl Images {
    pub(super) fn new(rate: f32, part: usize) -> Self {
        let [x, near, far, z] = PLACES[part];
        let front = Perspective::new(rate, Spot(x, near, z));
        let back = Perspective::new(rate, Spot(x, far, z));
        let max = front
            .rays
            .iter()
            .chain(&back.rays)
            .flat_map(|r| r.lag)
            .max()
            .unwrap();
        let n = (max + 1).next_power_of_two();
        Self {
            front,
            back,
            line: vec![[0.; 3]; n].into_boxed_slice(),
            pos: 0,
            mask: n - 1,
            wall: 0.,
            filter: pole(1340., rate),
            near: [0.; 2],
            air: pole(10500., rate),
        }
    }
    #[inline]
    pub(super) fn process(&mut self, source: Frame, distance: f32) -> Frame {
        for (y, x) in self.near.iter_mut().zip(source) {
            *y += self.air * (x - *y);
        }
        let mid = (self.near[0] + self.near[1]) * 0.5;
        let side = (self.near[0] - self.near[1]) * 0.5;
        self.wall += self.filter * (mid - self.wall);
        self.line[self.pos] = [self.wall, mid - self.wall, side];
        let near = self.front.read(&self.line, self.pos, self.mask);
        let far = self.back.read(&self.line, self.pos, self.mask);
        self.pos = (self.pos + 1) & self.mask;
        [
            near[0] + distance * (far[0] - near[0]),
            near[1] + distance * (far[1] - near[1]),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn six_distinct_surfaces_are_causal_and_track_the_players() {
        for rate in [44100., 48000., 96000.] {
            for part in 0..COUNT {
                let desk = Images::new(rate, part);
                for angle in [&desk.front, &desk.back] {
                    let rays = &angle.rays;
                    assert!(
                        rays.iter()
                            .flat_map(|r| r.lag)
                            .all(|k| k > 0 && k <= desk.mask)
                    );
                    // Left wall reaches the left ear first, right wall the right.
                    assert!(rays[0].lag[0] < rays[0].lag[1]);
                    assert!(rays[1].lag[0] > rays[1].lag[1]);
                    assert!(
                        rays.iter()
                            .all(|r| r.lag[0].abs_diff(r.lag[1]) as f32
                                <= rate * (2. * EAR / C) + 1.)
                    );
                }
                assert!(desk.back.rays[2].lag[0] < desk.front.rays[2].lag[0]);
            }
            let guitar = Images::new(rate, 2);
            let mallet = Images::new(rate, 4);
            assert!(guitar.front.rays[0].lag[0] < mallet.front.rays[0].lag[0]);
        }
    }
    #[test]
    fn opposite_polarities_still_reach_the_side_walls_but_silence_does_not() {
        let mut desk = Images::new(48000., 2);
        let mut power = [0.; 2];
        for i in 0..9000 {
            let q = if i == 0 { [1., -1.] } else { [0.; 2] };
            let out = desk.process(q, 0.42);
            if !(9..=4800).contains(&i) {
                assert!(out.iter().all(|x| x.abs() < 1e-6));
            }
            for ear in 0..2 {
                power[ear] += out[ear] * out[ear];
            }
        }
        assert!(power.iter().all(|v| *v > 0.002 && *v < 1.));
    }
}
