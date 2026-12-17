//! A quiet harmonium stop. A pair of free reeds share one key. Air
//! passes a narrowing slot and the case emphasises different partials.
//! Slow bellows pressure changes both amplitude and the shape of the flow.
use super::{Mode, Touch};
use crate::dsp::Filter;
use crate::synth::{Damper, Frame, Note, Random, Wave, pole};
use std::f32::consts::PI;

#[derive(Default)]
struct Rank {
    tip: Mode,
    flex: Mode,
    aperture: f32,
    idle: f32,
    edge: Filter,
    case: Filter,
    centre: f32,
    cutoff: f32,
    low: f32,
    dc: f32,
}

impl Rank {
    fn new(hz: f32, rate: f32, colour: f32, r: &mut Random) -> Self {
        let aperture = 0.185 + 0.068 * r.signed();
        // Round the edge of the reed slot, remove the static flow.
        let idle = Self::slot(aperture);
        Self {
            tip: Mode::new(hz, 25., 1., rate),
            flex: Mode::new((6.24 * hz).min(rate * 0.32), 0.12, 0.075, rate),
            aperture,
            idle,
            case: Filter::default(),
            edge: Filter::default(),
            centre: (PI * (636. + 260. * colour + 89. * r.signed()) / rate).tan(),
            cutoff: (PI * (1490. + 1290. * colour) / rate).tan(),
            low: pole(68., rate),
            dc: 0.,
        }
    }
    #[inline]
    fn slot(gap: f32) -> f32 {
        0.5 * (gap + (gap * gap + 0.024).sqrt())
    }
    #[inline]
    fn next(&mut self, pressure: f32) -> f32 {
        let excursion = self.tip.step(0.) + self.flex.step(0.);
        let flow = Self::slot(self.aperture + excursion * pressure) - self.idle;
        self.dc += self.low * (flow - self.dc);
        let x = self.edge.low(flow - self.dc, self.cutoff, 1.52);
        x + 0.83 * self.case.split(x, self.centre, 0.83).1
    }
}

#[derive(Default)]
pub(super) struct Harmonium {
    pair: [Rank; 2],
    pulse: Mode,
    gesture: Mode,
    reservoir: f32,
    speed: f32,
    pressure: f32,
    gain: Frame,
    wait: u32,
    pub(super) damper: Damper,
    pub(super) active: bool,
}

impl Harmonium {
    pub(super) fn start(n: &Note, w: &Wave, t: Touch, r: &mut Random) -> Self {
        let f = n.hz(r);
        let tremor = 0.0012 + 0.0013 * r.unit();
        let shade = 0.54 * n.hardness(t) + 0.46 * t.metal;
        let rate = w.rate;
        Self {
            pair: [
                Rank::new(f * (1. - tremor * 0.37), rate, shade, r),
                Rank::new(f * (1. + tremor * 0.63), rate, shade, r),
            ],
            pulse: Mode::new(0.38 + 0.10 * r.unit(), 10., 0.074, rate),
            gesture: Mode::new(0.13 + 0.043 * r.unit(), 12., 0.22, rate),
            reservoir: 0.,
            speed: pole(0.29 / n.rise.max(0.19), rate),
            pressure: 0.83 + 0.37 * n.velocity,
            gain: n.stereo(),
            wait: (n.delay * rate).ceil() as u32,
            damper: Damper::for_note(n, rate, 0.16 + 0.27 * t.sustain),
            active: true,
        }
    }
    #[inline]
    pub(super) fn sample(&mut self, out: &mut Frame) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        let valve = self.damper.tick();
        if self.damper.done() {
            self.active = false;
            return;
        }
        self.reservoir += self.speed * (1. - self.reservoir);
        let p =
            self.reservoir * self.pressure * (0.81 + self.gesture.step(0.) + self.pulse.step(0.));
        let x = self.pair[0].next(p);
        let y = self.pair[1].next(p * 0.81);
        let energy = valve * self.reservoir;
        out[0] += self.gain[0] * (0.88 * x + 0.37 * y) * energy;
        out[1] += self.gain[1] * (0.58 * x + 0.69 * y) * energy;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rhythm::{Art, Value};
    use crate::synth::Colour;

    #[test]
    fn reeds_respect_delays_hold_pitch_then_close_the_valve() {
        for rate in [44100., 48000., 96000.] {
            let w = Wave::new(rate);
            let note = Note {
                colour: Colour::Harmonium,
                midi: 57,
                gate: Some(Value::new(16, Art::Line).play(0, 1., 0., 1.)),
                gain: 0.011,
                pan: 0.09,
                delay: 0.125,
                tone: 0.37,
                velocity: 0.45,
                rise: 0.52,
                fall: 2.,
            };
            let mut v = Harmonium::start(&note, &w, Touch::default(), &mut Random::new(7));
            let mut partials = [[0_f32; 2]; 3];
            let mut prior = 0.;
            let mut difference = 0.;
            for i in 0..(rate * 5.) as u32 {
                let mut out = [0.; 2];
                if v.active {
                    v.sample(&mut out);
                }
                let time = i as f32 / rate - note.delay;
                if time < 0. || time > 4. {
                    assert_eq!(out, [0.; 2]);
                }
                assert!((out[0] - prior).abs() < 0.003);
                prior = out[0];
                if (0.8..1.8).contains(&time) {
                    let phase = std::f32::consts::TAU * 220. * time;
                    for (k, p) in partials.iter_mut().enumerate() {
                        let (s, c) = ((k + 1) as f32 * phase).sin_cos();
                        p[0] += s * out[0];
                        p[1] += c * out[0];
                    }
                    difference += (out[0] - out[1]).abs();
                }
            }
            let amp = partials.map(|[x, y]| x.hypot(y) / rate);
            assert!(amp[0] > 0.0005 && amp[1] > 0.05 * amp[0], "{amp:?}");
            assert!(difference / rate > 0.0001);
            assert!(!v.active);
        }
    }
}
