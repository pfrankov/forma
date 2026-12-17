//! Sources stay separate until they have a perspective. Direct paths,
//! first reflections, room return and tempo delay receive different mixes.
use crate::synth::{Frame, pole};
mod double;
mod images;
use images::Images;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Part {
    Bass,
    Kit,
    Pluck,
    Keys,
    Wood,
    Bow,
    Wind,
    Mist,
}
pub const fn flag(part: Part) -> u8 {
    1 << part as usize
}
pub const PLAYERS: usize = Part::Mist as usize;
pub const COUNT: usize = PLAYERS + 1;
#[derive(Clone, Copy, Default)]
pub struct Position {
    pub distance: f32,
    pub balance: f32,
}
pub type Tracks = [Frame; COUNT];

#[derive(Default, Clone, Copy)]
pub struct Sends {
    pub direct: Frame,
    pub walls: Frame,
    pub kit: Frame,
    pub crossed: Frame,
    pub hall: Frame,
    pub repeat: Frame,
    pub focus: f32,
    pub reference: Frame,
}

struct Strip {
    started: bool,
    high: Frame,
    low: Frame,
    attack: Frame,
    room_body: Frame,
    room_low: Frame,
    edge: f32,
    corner: f32,
    low_cut: f32,
    light: f32,
    depth: f32,
    hi: f32,
    lo: f32,
    presence: f32,
    dry: f32,
    early: f32,
    cross: f32,
    late: f32,
    delay: f32,
    distance: f32,
    images: Images,
    pan: Frame,
}

impl Strip {
    fn new(rate: f32, part: usize) -> Self {
        Self {
            started: false,
            high: [0.; 2],
            low: [0.; 2],
            attack: [0.; 2],
            room_body: [0.; 2],
            room_low: [0.; 2],
            // Tie the direct presence band to Hz. A fixed per-sample
            // coefficient moves the shelf up an octave at 96 kHz.
            edge: pole(if part >= 2 { 2430. } else { 1050. }, rate),
            corner: pole(1750., rate),
            low_cut: pole(if part < 2 { 345. } else { 307. }, rate),
            light: 0.,
            depth: 0.,
            hi: 0.,
            lo: 0.,
            presence: 0.,
            dry: 0.,
            early: 0.,
            cross: 0.,
            late: 0.,
            delay: 0.,
            distance: 0.,
            images: Images::new(rate, part),
            pan: [1.; 2],
        }
    }

    // Closer sources keep their bright attack and arrive well before the
    // reverb. For recessed ones the first reflection nearly meets the onset.
    fn place(&mut self, rate: f32, d: f32, base_cut: f32, level: f32, echo: f32, send: f32) {
        self.distance = d;
        self.hi = pole(2430. + 14800. * (1. - d).powi(2), rate);
        self.lo = pole(base_cut + 39. * d * d, rate);
        self.presence = (0.25 - 0.43 * d) * send;
        self.dry = level * (1.14 - 0.79 * d);
        self.early = level * send * (0.19 + d * 0.95);
        self.late = level * send * (0.045 + 1.1 * d * d);
        self.delay = level * echo * (0.41 + d * 0.57);
    }
    #[inline]
    fn route(&mut self, signal: Frame, send: &mut Sends, duck: f32) -> Frame {
        let mut body = [0.; 2];
        let mut reflected = [0.; 2];
        for (j, sample) in signal.into_iter().enumerate() {
            let x = sample * self.pan[j];
            self.high[j] += self.hi * (x - self.high[j]);
            self.low[j] += self.lo * (self.high[j] - self.low[j]);
            let band = self.high[j] - self.low[j];
            self.attack[j] += self.edge * (band - self.attack[j]);
            let present = band + (band - self.attack[j]) * self.presence;
            let direct = self.dry * present * duck;
            send.direct[j] += direct;
            // Exactly the same seat, bandwidth, attenuation and ensemble
            // dynamics as the direct route. No feed from a raw stem.
            send.crossed[j] += self.cross * direct;
            // Reflections leave the instrument before the direct
            // distance filter. Preserve each side of a stereo source.
            let source = (x - self.low[j]) * duck;
            self.room_body[j] += self.corner * (source - self.room_body[j]);
            self.room_low[j] += self.low_cut * (source - self.room_low[j]);
            let detail = source - self.room_body[j];
            // The lower octave remains close. Give the short-lived
            // overtones more space than the fundamental, especially
            // at the back of the room. Nothing excites a silent lane.
            reflected[j] = source - self.depth * self.room_low[j] + self.light * detail;
            body[j] = band * duck;
            send.repeat[j] += self.delay * body[j];
        }
        let walls = self.images.process(reflected, self.distance);
        for j in 0..2 {
            send.walls[j] += self.early * walls[j];
            send.hall[j] +=
                self.late * (walls[j] * 1.65 * (1. - self.distance) + reflected[j] * self.distance);
        }
        body
    }
}

pub struct Stage {
    pub positions: [Position; PLAYERS],
    pub lead: Option<Part>,
    strips: [Strip; COUNT],
    double: double::Double,
    rate: f32,
    front: [f32; COUNT],
    attack: f32,
    release: f32,
    envelope: f32,
    space: f32,
    pub electronic: f32,
    pub neon: f32,
    pub echo: f32,
    pub back_wall: f32,
    pub perspective: f32,
}
impl Stage {
    fn drum_send(&self) -> f32 {
        self.space * self.electronic * 0.83
    }
    pub fn contact_send(&self) -> f32 {
        1.71 * self.space * self.back_wall
    }
    pub fn describe(&self, out: &mut [crate::trace::Channel]) {
        let hz = |g: f32| -(1. - g).ln() * self.rate / std::f32::consts::TAU;
        for (ch, s) in out.iter_mut().zip(&self.strips) {
            ch.distance = s.distance;
            ch.wall_focus = s.light;
            ch.wall_low = hz(s.low_cut);
            ch.pan = 0.5 * (s.pan[1] * s.pan[1] - s.pan[0] * s.pan[0]);
            ch.high = hz(s.hi);
            ch.low = hz(s.lo);
            ch.direct = s.dry;
            ch.early = s.early * self.space;
            ch.late = s.late * self.space;
            ch.delay = s.delay * self.space;
            ch.crossed = s.cross * s.dry * self.space;
        }
        out[Part::Kit as usize].drum_room = self.drum_send();
        out[Part::Kit as usize].contact_send = self.contact_send();
    }
    pub fn new(rate: f32) -> Self {
        Self {
            positions: [Position::default(); PLAYERS],
            lead: None,
            double: double::Double::new(rate),
            strips: std::array::from_fn(|i| Strip::new(rate, i)),
            rate,
            front: [0.; COUNT],
            attack: pole(36., rate),
            release: pole(1.08, rate),
            envelope: 0.,
            space: 0.,
            electronic: 0.,
            neon: 0.,
            echo: 0.,
            back_wall: 0.,
            perspective: 0.5,
        }
    }
    pub fn update(
        &mut self,
        audition: Option<Part>,
        depth: f32,
        space: f32,
        frames: usize,
        first: bool,
    ) {
        self.space = space;
        let slew = if first {
            1.
        } else {
            1. - (-(frames as f32) / (self.rate * 0.82)).exp()
        };
        // Seats are fixed. The room breathes with whole passages over
        // several seconds. No event gets to take control of the stage.
        let drift = (self.perspective - 0.5) * depth;
        let travel = [0., 0., 0.32, 0.34, 0.33, 0.21, 0.32, 0.037];
        // A chair has one job throughout the piece. During a rest
        // the keyboard accompaniment cannot become its own soloist.
        let solo = audition.or(self.lead);
        let mut layout = [0., 0., 0.20, 0.24, 0.19, 0.20, 0.23, 0.];
        if let Some(lead) = solo {
            layout[lead as usize] = if audition.is_some() {
                1.
            } else {
                0.98 - 0.14 * self.neon
            };
        }
        for (f, target) in self.front.iter_mut().zip(layout) {
            *f += slew * (target - *f);
        }
        // Distances, filtering, level, tempo send and room send. Bass is
        // anchored. The long voices and grains sit beyond the soloists.
        let positions = [
            (0.056, 16., 1.03, 0., 0.57),
            (0.156, 22., 1.16, 0.031, 1.24),
            (0.53, 107., 1.19, 0.72, 1.15),
            (0.52, 69., 1.22, 0.56, 1.14),
            (0.66, 143., 0.96, 0.19, 1.05),
            (0.84, 28., 1.21, 0.06, 1.05),
            (0.65, 109., 1.19, 0.53, 1.11),
            (0.97, 79., 1.22, 0.07, 1.10),
        ];
        let e = self.electronic;
        let cross = [
            0.33 + 0.41 * e,
            0.31 + 0.49 * e,
            0.11 + 0.43 * e,
            0.24 + 0.19 * e,
            0.11,
            0.34,
            0.26,
            0.,
        ];
        for (i, (base, cut, level, echo, room)) in positions.into_iter().enumerate() {
            let focus = self.front[i];
            let distance = if i < 2 {
                base
            } else {
                let front = if i == Part::Bow as usize {
                    0.63
                } else if i == Part::Wind as usize {
                    0.22
                } else if i == Part::Wood as usize {
                    0.14
                } else {
                    0.028
                };
                let role = base + (front - base) * focus;
                let shift = if audition.is_some_and(|p| p as usize == i) {
                    0.
                } else {
                    travel[i] * drift
                };
                0.4 + (role - 0.4) * depth + shift
            };
            let mut d = distance.clamp(0., 1.);
            if let Some(seat) = self.positions.get(i) {
                d = d * (1. - seat.distance.abs()) + seat.distance.max(0.);
                self.strips[i].pan = [(1. - seat.balance).sqrt(), (1. + seat.balance).sqrt()];
            }
            let bias = if i == Part::Bow as usize || i == Part::Mist as usize {
                1.03 + 0.39 * self.electronic
            } else {
                1.
            };
            // Independent room and echo returns. The kick keeps its edge.
            let strip = &mut self.strips[i];
            strip.place(self.rate, d, cut, level * bias, echo, room);
            strip.cross = cross[i];
            let pitched = i >= 2 && i != Part::Mist as usize;
            let acoustic = (1. - self.electronic - self.neon).clamp(0., 1.);
            // Send less of a pitched note's body into the walls so the
            // upper partials can linger without duplicating the low chord.
            strip.depth = if pitched { 0.84 + 0.13 * d } else { 0.70 };
            strip.light = if pitched {
                (1.03 + 1.56 * d)
                    * (0.79 + 0.42 * depth)
                    * (1. + 0.30 * self.electronic - 0.22 * acoustic)
            } else if i == Part::Mist as usize {
                0.14
            } else {
                0.34
            };
            if pitched {
                strip.early *= (1.08 + 0.17 * d) * (1. + 0.28 * self.electronic - 0.08 * acoustic);
                strip.late *= (1.04 + 0.17 * d) * (1. - 0.19 * acoustic);
                strip.dry *= 1. + 0.077 * acoustic * (1. - d);
                // Front seats keep a distinct edge above the reflected sound.
                strip.presence += (1.62 + 0.35 * self.electronic) * (1. - d);
            }
            if i == Part::Bass as usize {
                // Only the filtered upper edge returns in tempo. The
                // delay network strips out the low fundamental.
                strip.delay += 0.24 * self.electronic;
                strip.presence += 0.54 * self.electronic;
            } else if i == Part::Keys as usize {
                strip.early += self.neon * 0.13;
                strip.dry *= 1. - 0.22 * self.neon;
                strip.late += self.neon * 1.17;
                strip.delay += self.neon * 0.49;
                strip.late += self.electronic * 1.26;
                // The throw belongs to the final played chord. Keep its
                // direct onset below the return as the filter closes.
                let dub = ((self.echo - 2.9) * 0.26).clamp(0., 1.) * self.electronic;
                strip.delay *= 1. + self.electronic * (0.74 * self.echo + 0.08) + 1.18 * dub;
                strip.dry *= 1. - 0.18 * dub;
            } else if i == Part::Pluck as usize {
                strip.early += self.neon * 0.17;
                strip.late += self.neon * 0.63 + self.electronic * 0.80;
                strip.delay += self.neon * 0.54 + self.electronic * 0.72;
            } else if i == Part::Bow as usize {
                strip.late += self.neon * 0.28;
                strip.hi += (1. - strip.hi) * pole(2450. * self.neon, self.rate);
            } else if i == Part::Kit as usize {
                strip.delay *= 1. - self.electronic;
                strip.dry *= 1.015;
                strip.presence += 0.15 * self.electronic;
                // Keep the low drum out of the long return. The upper
                // contact has a separate send for the planned accents.
                strip.late *= 1. - self.electronic;
                strip.depth = 1.;
                strip.early *= 1. - 0.41 * self.electronic;
            }
            if i >= 2 && !audition.is_some_and(|p| p as usize == i) {
                // Fixed taps are crossfaded in Images. Nothing retimes a
                // sounding delay. At the front, clear the space directly
                // after the transient; at a distance let the air linger.
                strip.early *= 1. + 0.40 * drift;
                strip.late *= (1. + 0.91 * drift) * (1. + 0.48 * self.electronic);
                strip.delay *= 1. + 0.39 * drift;
                if i == Part::Keys as usize {
                    strip.presence -= self.electronic * (0.09 + 0.18 * drift);
                }
            }
        }
    }
    #[inline]
    pub fn mix(&mut self, parts: Tracks) -> Sends {
        let mut sends = Sends::default();
        let mut activity = 0.;
        for (f, signal) in self.front[2..5].iter().zip(&parts[2..5]) {
            activity += f * (signal[0].abs() + signal[1].abs());
        }
        let air = parts[Part::Wind as usize];
        activity += self.front[Part::Wind as usize] * (air[0].abs() + air[1].abs());
        let k = if activity > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope += (activity - self.envelope) * k;
        // Leave a sustained floor under the foreground, and open the
        // tempo return in its rests. The wind chair can also carry a tune.
        sends.focus = (16. * self.envelope).min(0.50);
        let depth = (self.envelope * 10.).min(0.23);
        let drum_send = self.drum_send();
        for (i, (strip, signal)) in self.strips.iter_mut().zip(parts).enumerate() {
            // Until the first sample the filters and the entire reflection
            // ring are zero. Once started, always let the tail run.
            if !strip.started {
                if signal == [0.; 2] {
                    continue;
                }
                strip.started = true;
            }
            let duck = match i {
                x if x == Part::Bow as usize || x == Part::Mist as usize => 1. - depth * 0.91,
                x if x == Part::Pluck as usize || x == Part::Keys as usize => {
                    1. - depth * (1. - self.front[i])
                }
                _ => 1.,
            };
            let body = strip.route(signal, &mut sends, duck);
            if i == Part::Kit as usize {
                sends.kit = body.map(|sample| sample * drum_send);
            }
        }
        let ensemble = self.double.process(sends.crossed);
        // Keep the side information, return less identical delayed
        // material to the centre. The low end stays with the direct path.
        let centre = (ensemble[0] + ensemble[1]) * (0.12 + 0.095 * self.electronic);
        for (i, v) in ensemble.into_iter().enumerate() {
            sends.crossed[i] = (v - centre) * self.space;
            sends.walls[i] *= self.space;
            sends.hall[i] *= self.space;
            sends.repeat[i] *= self.space;
        }
        sends
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_entrance_keeps_the_first_reflection_and_the_whole_tail() {
        let mut late = Stage::new(48000.);
        let mut running = Stage::new(48000.);
        for strip in &mut running.strips {
            strip.started = true;
        }
        let part = Part::Pluck as usize;
        let mut wet = 0.;
        for i in 0..6000 {
            if i == 0 || i == 380 || i == 900 {
                for stage in [&mut late, &mut running] {
                    stage.update(None, 0.81, 0.74, 128, true);
                }
            }
            let mut input = Tracks::default();
            if i == 513 {
                input[part] = [0., -0.4];
            }
            let a = late.mix(input);
            let b = running.mix(input);
            assert_eq!(late.strips[part].started, i >= 513);
            assert!(!late.strips[Part::Kit as usize].started);
            assert_eq!(a.direct, b.direct);
            assert_eq!(a.walls, b.walls);
            assert_eq!(a.hall, b.hall);
            if i > 513 {
                wet += a.walls[0].abs() + a.walls[1].abs();
            }
        }
        assert!(wet > 0.);
    }

    #[test]
    fn changing_the_perspective_keeps_the_foundation_and_the_seats() {
        let mut stage = Stage::new(48000.);
        for setting in 0..3 {
            stage.electronic = if setting == 0 { 1. } else { 0. };
            stage.neon = if setting == 1 { 1. } else { 0. };
            stage.positions[Part::Keys as usize].balance = 0.27;
            let mut read = |d| {
                stage.perspective = d;
                stage.update(None, 0.82, 0.70, 128, true);
                stage
                    .strips
                    .each_ref()
                    .map(|s| [s.distance, s.dry, s.early, s.late, s.pan[0], s.pan[1]])
            };
            let near = read(0.18);
            let far = read(0.89);
            assert_eq!(near[..2], far[..2]);
            for i in 2..=6 {
                assert_eq!(near[i][4..], far[i][4..]);
                assert!(far[i][0] > near[i][0] && far[i][1] < near[i][1]);
                assert!(far[i][2] > near[i][2] && far[i][3] > near[i][3]);
            }
        }
    }
    #[test]
    fn a_sung_part_stays_forward_across_rests_and_the_crossfeed_uses_its_seat() {
        for lead in [Part::Pluck, Part::Wind, Part::Wood, Part::Keys] {
            let mut stage = Stage::new(48000.);
            stage.lead = Some(lead);
            stage.update(None, 0.87, 0.73, 128, true);
            let i = lead as usize;
            let singer = stage.strips[i].distance;
            if lead != Part::Keys {
                assert!(singer + 0.12 < stage.strips[Part::Keys as usize].distance);
            }
            assert!(singer + 0.30 < stage.strips[Part::Bow as usize].distance);
            stage.mix(Tracks::default());
            assert_eq!(singer, stage.strips[i].distance);
            let mut input = Tracks::default();
            input[i] = [0.39, -0.27];
            stage.positions[i].balance = 1.;
            stage.update(None, 0.87, 0.73, 128, true);
            let strip = &mut stage.strips[i];
            let mut sums = Sends::default();
            strip.route(input[i], &mut sums, 0.77);
            assert_eq!(sums.direct[0], 0.);
            assert_eq!(sums.crossed[0], 0.);
            assert_ne!(sums.direct[1], 0.);
            assert_eq!(sums.crossed[1], strip.cross * sums.direct[1]);
            stage.update(None, 0.87, 0., 128, true);
            let mut reported = [crate::trace::Channel::default(); COUNT];
            stage.describe(&mut reported);
            assert!(
                reported
                    .iter()
                    .all(|c| c.crossed == 0. && c.early == 0. && c.late == 0. && c.delay == 0.)
            );
        }
    }

    #[test]
    fn distance_moves_the_same_impulse_behind_the_direct_sound() {
        fn response(d: f32) -> (f32, f32, usize) {
            let mut strip = Strip::new(48000., Part::Keys as usize);
            strip.place(48000., d, 65., 1., 0., 1.);
            let mut direct = 0.;
            let mut wet = 0.;
            let mut peak = 0.;
            let mut t = 0;
            for i in 0..4800 {
                let mut out = Sends::default();
                strip.route([if i == 0 { 1. } else { 0. }; 2], &mut out, 1.);
                direct += out.direct[0].powi(2);
                wet += out.hall[0].powi(2) + out.walls[0].powi(2);
                if out.walls[0].abs() > peak {
                    peak = out.walls[0].abs();
                    t = i;
                }
            }
            (direct, 10. * (direct / wet).log10(), t)
        }
        let near = response(0.06);
        let mid = response(0.49);
        let far = response(0.88);
        println!("direct energy, direct/send dB, strongest wall tap: {near:?}, {mid:?}, {far:?}");
        assert!(near.0 > mid.0 && mid.0 > far.0);
        assert!(near.1 > mid.1 + 6. && mid.1 > far.1 + 6.);
        assert!(near.2 > far.2 + 800);
    }

    #[test]
    fn direct_edge_and_low_reflections_follow_the_seat_across_rates() {
        fn response(rate: f32, lane: Part, hz: f32, depth: f32) -> [f32; 2] {
            let mut stage = Stage::new(rate);
            stage.electronic = 1.;
            stage.perspective = depth;
            stage.update(None, 0.82, 0.56, 128, true);
            let strip = &mut stage.strips[lane as usize];
            let mut direct = 0.;
            let mut wall = 0.;
            for k in 0..(rate * 0.2) as usize {
                let x = (std::f32::consts::TAU * hz * k as f32 / rate).sin();
                let mut sends = Sends::default();
                strip.route([x; 2], &mut sends, 1.);
                if k >= (rate * 0.1) as usize {
                    for side in 0..2 {
                        direct += sends.direct[side].powi(2);
                        wall += sends.walls[side].powi(2);
                    }
                }
            }
            [direct, wall].map(|power| (power / (rate * 0.1)).sqrt())
        }
        for rate in [44100., 48000., 96000.] {
            // Direct gain at 4.2 kHz relative to the body at 200 Hz.
            // The kit already has its own bright contact and short room.
            let kit = |hz| response(rate, Part::Kit, hz, 0.5)[0];
            assert!(kit(4200.) < 1.35 * kit(200.));
            for part in [Part::Pluck, Part::Keys] {
                let [body, wall] = response(rate, part, 200., 0.5);
                let [edge, _] = response(rate, part, 4200., 0.5);
                assert!((1.6..2.).contains(&(edge / body)));
                assert!(wall < 0.6 * body);
                let [near, front] = response(rate, part, 4200., 0.1);
                let [far, back] = response(rate, part, 4200., 0.9);
                assert!(near > 1.5 * far && back > 2. * front);
            }
        }
    }
}
