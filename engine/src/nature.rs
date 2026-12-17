//! A small acoustic landscape around Meditation. The clock supplies an
//! interpolation between habitats, never the date or location. Neither the
//! scheduler nor its noise generators consume a number from the score.
mod calls;
mod water;

use crate::synth::{Frame, Random, Wave, pole};
use calls::Calls;
use water::Water;

pub const OFF: f32 = -2.;
// Onset and end have zero slope. Fronts can cross the clock boundary.
fn front(position: f32, peak: f32, end: f32) -> f32 {
    let a = if position < peak {
        position / peak
    } else {
        ((end - position) / (end - peak)).max(0.)
    };
    a * a * (3. - 2. * a)
}

const FIELD: [[f32; 5]; 5] = [
    // song, insect, ripples, leaves, receding shore
    [1.0, 0., 0.36, 0.49, 0.],
    [0.21, 0., 1.0, 0.92, 0.],
    [0., 1., 0.42, 0.53, 0.18],
    [0., 0.18, 0.06, 0.13, 1.],
    [0., 0., 0.72, 0.52, 0.],
];

#[derive(Default, Clone, Copy)]
struct Air {
    low: f32,
    mid: f32,
    top: f32,
    dust: f32,
    wash: f32,
}

impl Air {
    #[inline]
    fn next(
        &mut self,
        noise: f32,
        k: &[f32; 5],
        breeze: f32,
        roll: f32,
        spray: f32,
        rustle: f32,
    ) -> f32 {
        self.top += k[0] * (noise - self.top);
        self.mid += k[1] * (self.top - self.mid);
        self.low += k[2] * (self.mid - self.low);
        self.wash += k[3] * (self.low - self.wash);
        self.dust += k[4] * (noise - self.dust);
        // Movement of branches, finer rustle and a short receding wash.
        let wind = (self.mid - self.low) * 0.61 + (self.low - self.wash) * 1.6;
        let leaf = (self.dust - self.top) * rustle + (self.top - self.mid) * 0.23;
        let water = 2.6 * (self.low - self.wash) + 0.61 * (self.mid - self.low);
        let hiss = self.top - self.mid + 0.24 * (self.dust - self.top);
        breeze * (wind + leaf) + roll * water + spray * hiss
    }
}

pub(crate) struct Landscape {
    air: [Air; 2],
    cutoff: [f32; 5],
    water: Water,
    birds: Calls,
    insects: Calls,
    wind: Random,
    foam: Random,
    time: f32,
    swell: Frame,
    spray: Frame,
    retreat: f32,
    gust: f32,
    ruffle: [f32; 2],
    rustle: [f32; 2],
    bed: [f32; 2],
    depth: [f32; 5],
    fade: f32,
    step: f32,
    occupied: f32,
    gap: f32,
    distance: f32,
    fade_air: f32,
    scene: f32,
}

impl Landscape {
    pub fn new(rate: f32, seed: u32) -> Self {
        let mut wind = Random::at(seed, 107, 8);
        Self {
            air: Default::default(),
            cutoff: [1510., 594., 184., 78., 3240.].map(|hz| pole(hz, rate)),
            water: Water::new(rate, seed),
            birds: Calls::new(rate, seed, false),
            insects: Calls::new(rate, seed, true),
            time: wind.unit() * 75.,
            swell: [0.; 2],
            spray: [0.; 2],
            gust: 0.35,
            retreat: wind.unit() * 0.7,
            ruffle: [0.; 2],
            rustle: [0.; 2],
            wind,
            foam: Random::at(seed, 18, 11),
            depth: [0.; 5],
            bed: [0.; 2],
            fade: 0.,
            step: 0.,
            occupied: 0.,
            gap: f32::INFINITY,
            distance: 1.,
            fade_air: pole(18., rate),
            scene: OFF,
        }
    }

    fn habitat(phase: f32) -> [f32; 5] {
        if phase < 0. {
            return FIELD[4];
        }
        let index = phase as usize & 3;
        let u = phase.fract();
        let blend = u * u * (3. - 2. * u);
        std::array::from_fn(|i| {
            let a = FIELD[index][i];
            a + (FIELD[(index + 1) & 3][i] - a) * blend
        })
    }

    pub fn reserve(&mut self, room: f32) {
        self.gap = room;
    }
    pub fn direction(&mut self, duration: f32) {
        self.occupied = self.occupied.max((duration + 0.22).clamp(0.38, 3.5));
    }

    pub fn update(&mut self, phase: f32, amount: f32, rate: f32, frames: usize) {
        let dt = frames as f32 / rate;
        let active = phase > OFF && amount > 0.;
        let gain = if active { amount } else { 0. };
        if self.fade <= 0.00001 && !active {
            self.occupied = 0.;
            self.scene = OFF;
            self.fade = 0.;
            self.step = 0.;
            return;
        }
        self.step = ((gain - self.fade) * (1. - (-dt / if active { 1.24 } else { 0.31 }).exp()))
            / frames as f32;
        if active {
            let target = Self::habitat(phase);
            let f = if self.scene == OFF {
                1.
            } else {
                1. - (-dt / 7.).exp()
            };
            for (value, end) in self.depth.iter_mut().zip(target) {
                *value += f * (end - *value);
            }
            self.scene = phase;
        }
        self.occupied = (self.occupied - dt).max(0.);
        self.gap = (self.gap - dt).max(0.);
        let duck = if self.occupied > 0. { 0.61 } else { 1. };
        self.distance += (1. - (-dt / if duck < self.distance { 0.085 } else { 1.27 }).exp())
            * (duck - self.distance);
        self.time = (self.time + dt) % 3600.;
        let t = self.time;
        self.retreat += dt * (0.108 + 0.024 * (0.312 * t).sin() + 0.012 * (0.176 * t).cos());
        self.retreat = self.retreat.fract();
        let wind =
            0.49 + 0.22 * (0.37 * t).sin() + 0.14 * (0.887 * t).sin() + 0.12 * (1.587 * t).cos();
        self.gust += (wind - self.gust) * pole(0.57, 1. / dt);
        for i in 0..2 {
            // Broad swell travels across the shore. Fine rustles respond
            // to the same gust at different moments on the two sides.
            if self.wind.unit() < dt * (2.7 + self.gust * 8.) {
                self.ruffle[i] += (1. - self.ruffle[i]) * self.wind.unit();
            }
            self.ruffle[i] *= (-dt * 12.).exp();
            self.bed[i] = self.depth[3] * (0.16 + self.gust * (0.42 + 0.41 * self.ruffle[i]));
            // A low roller arrives before its breaking lip. The smaller
            // second crest has its own travel time and direction.
            let p = (self.retreat + (0.048 + 0.031 * wind) * i as f32).fract();
            let back = (self.retreat + 0.72 - 0.053 * i as f32).fract();
            let shoal = self.depth[4] * (0.56 + 0.48 * wind);
            let crest = front((p + 0.886).fract(), 0.064, 0.41);
            let wash = front(back, 0.096, 0.52) * (0.12 + 0.49 * self.gust);
            self.swell[i] = shoal * (0.06 + front(p, 0.178, 0.62) + 0.64 * wash);
            self.spray[i] = shoal * (crest + wash) * (0.81 + 0.52 * self.ruffle[i]);
        }
        self.water.flow(
            dt,
            self.depth[2]
                * (0.60 + 0.37 * wind + 0.21 * (0.76 * t).sin() + 0.12 * (0.32 * t).cos()),
            (self.spray[0] + self.spray[1]) * 0.93,
        );
    }

    pub fn report(&self, h: &mut crate::trace::Header) {
        if self.fade > 0.0001 {
            h.habitat = if self.scene < 0. {
                5.
            } else {
                1. + (self.scene.round() as u8 % 4) as f32
            };
            h.wildlife = u8::from(self.depth[0] > 0.01 && self.birds.sounding()) as f32
                + 2. * u8::from(self.depth[1] > 0.01 && self.insects.sounding()) as f32;
            h.air_level = self.fade * self.distance;
        }
    }

    #[inline]
    pub fn next(&mut self, w: &Wave) -> Frame {
        self.fade += self.step;
        if self.fade <= 0. {
            return [0.; 2];
        }
        let y = self.foam.signed();
        let mut out = self.water.next(w);
        self.birds.sample(
            w,
            self.occupied > 0. || self.insects.phrase(),
            self.depth[0],
            self.gap,
            &mut out,
        );
        self.insects.sample(
            w,
            self.occupied > 0. || self.birds.phrase(),
            self.depth[1],
            self.gap,
            &mut out,
        );
        for (i, x) in out.iter_mut().enumerate() {
            self.rustle[i] += self.fade_air * (self.ruffle[i] - self.rustle[i]);
            let noise = self.foam.signed() * 0.83 + y * 0.44;
            *x += self.air[i].next(
                noise,
                &self.cutoff,
                0.0047 * self.bed[i],
                0.0134 * self.swell[i],
                0.0092 * self.spray[i],
                self.rustle[i],
            );
            *x *= self.fade * self.distance;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_leave_the_foreground_free_and_never_compete_at_twilight() {
        let rate = 48000.;
        let w = Wave::new(rate);
        for (phase, expected) in [(0., 1), (2., 2), (-1., 0), (3.5, 3)] {
            let mut field = Landscape::new(rate, 782357);
            let mut heard = 0;
            // Hold the melodic foreground past both usual first entrances.
            // Then allow natural gaps, including the handover at dawn.
            let seconds = if phase == 3.5 { 120 } else { 18 };
            for block in 0..375 * seconds {
                if block < 375 * 6 && block % 375 == 0 {
                    field.direction(1.);
                }
                field.update(phase, 1., rate, 128);
                for _ in 0..128 {
                    field.next(&w);
                    let bird = field.birds.phrase();
                    let insect = field.insects.phrase();
                    assert!(!(bird && insect));
                    if block < 375 * 6 {
                        assert!(!(bird || insect));
                    }
                    heard |= u8::from(bird) + 2 * u8::from(insect);
                }
            }
            assert_eq!(heard, expected, "phase {phase}");
            assert!(field.distance > 0.98);
        }
    }

    #[test]
    fn night_surf_breaks_then_recovers_in_both_channels() {
        let w = Wave::new(44100.);
        let mut field = Landscape::new(w.rate, 512175014);
        let mut peak = [0_f32; 2];
        let mut quiet = [f32::INFINITY; 2];
        let mut crests = 0;
        for block in 0..7400 {
            let last = field.spray[0];
            field.update(3., 1., w.rate, 128);
            if last < 0.22 && field.spray[0] >= 0.22 {
                crests += 1;
            }
            let mut power = [0.; 2];
            for _ in 0..128 {
                let y = field.next(&w);
                for i in 0..2 {
                    power[i] += y[i] * y[i];
                }
            }
            if block > 1200 {
                for i in 0..2 {
                    peak[i] = peak[i].max(power[i]);
                    quiet[i] = quiet[i].min(power[i]);
                }
            }
        }
        assert!(crests >= 2);
        for i in 0..2 {
            assert!(quiet[i] > 0. && peak[i] > 50. * quiet[i]);
        }
    }
}
