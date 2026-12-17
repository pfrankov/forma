//! A short cylindrical bore with a single reed. The sound comes from
//! the interaction of lip pressure, reed opening and the wave returning
//! from the open end. Excitation is a tongue release, not breath noise.
use crate::acoustic::Touch;
use crate::synth::{Damper, Frame, Note, Random, Wave, decay, pole};

pub struct Pipe {
    line: Box<[f32]>,
    pos: usize,
    delay: f32,
    reflect: f32,
    filter: f32,
    previous: f32,
    attack: f32,
    rise: f32,
    pub remaining: u32,
    wait: u32,
    pressure: f32,
    relax: f32,
    lip: f32,
    opening: f32,
    hold: f32,
    release: f32,
    finger: u32,
    shake: u32,
    breath: u32,
    rate: u32,
    level: f32,
    pan: Frame,
    low: f32,
    shape: f32,
    dark: f32,
    vent: f32,
    offset: f32,
    dc: f32,
    pub damper: Damper,
}
impl Pipe {
    pub fn new(rate: f32) -> Self {
        Self {
            line: vec![0.; (rate / 140.).ceil() as usize + 4].into_boxed_slice(),
            pos: 0,
            delay: 0.,
            reflect: 0.,
            filter: 0.,
            previous: 0.,
            attack: 1.,
            rise: 0.,
            remaining: 0,
            wait: 0,
            pressure: 0.,
            relax: 0.,
            lip: 0.,
            opening: 0.,
            hold: 0.,
            release: 0.,
            finger: 0,
            shake: 0,
            breath: 0,
            rate: 0,
            level: 0.,
            pan: [0.; 2],
            low: 0.,
            shape: 0.,
            dark: 0.,
            vent: 0.,
            offset: 0.,
            dc: pole(51., rate),
            damper: Damper::default(),
        }
    }
    pub fn excite(&mut self, n: &Note, w: &Wave, t: Touch, r: &mut Random) {
        let hz = n.hz(r);
        let hard = n.hardness(t);
        self.line.fill(0.);
        self.pos = 0;
        self.filter = pole(2210. + 1240. * hard + 2.4 * hz, w.rate);
        self.previous = 0.;
        self.delay = w.rate / (2. * hz) - (1. - self.filter) / self.filter;
        self.reflect = 0.967 + 0.017 * t.sustain;
        self.attack = 1.;
        self.rise = decay(0.017 + 0.021 * (1. - hard), w.rate);
        self.pressure = 0.458 + 0.076 * hard;
        self.relax = decay(0.064, w.rate);
        self.lip = 1.;
        self.opening = 0.256 + 0.073 * r.unit() + 0.028 * t.metal;
        self.wait = (w.rate * n.delay) as u32;
        let life = n.fall * (0.67 + 0.68 * t.sustain);
        self.remaining = (w.rate * life * 5.3) as u32;
        self.hold = 1.;
        self.release = decay(n.rise * 1.31, w.rate);
        self.level = 1.;
        self.pan = n.stereo();
        self.damper = Damper::for_note(n, w.rate, 0.104);
        self.finger = r.next();
        self.shake = w.delta(4.3 + 1.3 * r.unit());
        self.breath = r.next();
        self.rate = w.delta(0.31 + 0.22 * r.unit());
        self.offset = 0.;
        self.low = 0.;
        self.vent = 0.;
        self.shape = pole(810. + 1970. * hard, w.rate);
        self.dark = decay(life, w.rate);
    }

    // Solve delta + (aperture * flow velocity) = pressure - 2*return
    // for the pressure drop. A bounded opening and two Newton steps are
    // sufficient in the playable range.
    #[inline(always)]
    fn flow(p: f32, z: f32) -> f32 {
        if p >= 1. {
            return 0.;
        }
        let y = p.abs();
        let mut v = (y + 0.25 * z * z).sqrt() - 0.5 * z;
        for _ in 0..2 {
            let v2 = v * v;
            let a = if p >= 0. { -z } else { z };
            v -= (v2 + v * (z + a * v2) - y) / (2. * v + z + 3. * a * v2);
        }
        if p >= 0. {
            z * v * (1. - v * v)
        } else {
            -z * v * (1. + v * v)
        }
    }

    #[inline]
    pub fn tick(&mut self, w: &Wave, level: f32, out: &mut Frame) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        self.breath = self.breath.wrapping_add(self.rate);
        self.finger = self.finger.wrapping_add(self.shake);
        let air = w.sin(self.breath);
        let hand = w.sin(self.finger);
        let length = self.delay * (1. + 0.012 * self.lip + 0.0031 * hand + 0.0019 * air);
        let d = length as usize;
        let n = self.line.len();
        let i = if self.pos >= d {
            self.pos - d
        } else {
            self.pos + n - d
        };
        let j = if i > 0 { i - 1 } else { n - 1 };
        let past = self.line[i] + (self.line[j] - self.line[i]) * (length - d as f32);
        self.previous += self.filter * (past - self.previous);
        let reflected = -self.previous * self.reflect / (1. + 0.11 * self.previous * self.previous);
        let pressure = (1. - self.attack) * self.pressure;
        let swell = 0.96 + 0.042 * air + 0.015 * hand + 0.033 * w.sin(self.breath.wrapping_mul(3));
        let breath = pressure * swell;
        let lip = self.opening * (0.97 + 0.057 * air + 0.036 * hand);
        let flow = Self::flow(breath - 2. * reflected, lip);
        self.line[self.pos] = (reflected + flow).clamp(-0.85, 0.85);
        self.pos += 1;
        if self.pos == n {
            self.pos = 0;
        }
        let internal = 2. * reflected + flow;
        self.low += self.shape * (internal - self.low);
        self.offset += self.dc * (self.low - self.offset);
        let sound = self.low - self.offset;
        self.vent += 0.44 * self.shape * (sound - self.vent);
        let amp = self.damper.tick()
            * self.level
            * (1. - self.hold)
            * (self.remaining as f32 / (0.05 * w.rate)).min(1.)
            * level
            * 2.39;
        out[0] += (0.77 * sound + 0.23 * self.vent) * amp * self.pan[0];
        out[1] += (0.58 * sound + 0.46 * self.vent) * amp * self.pan[1];
        self.hold *= self.release;
        self.attack *= self.rise;
        self.lip *= self.relax;
        self.level *= self.dark;
        self.remaining -= 1;
        if self.damper.done() {
            self.remaining = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_and_firm_notes_speak_across_the_register() {
        let mut rng = Random::new(12753);
        for rate in [44100., 48000., 96000.] {
            let w = Wave::new(rate);
            let mut pipe = Pipe::new(rate);
            for (pressure, stroke) in [(0., 0.16), (0.45, 0.56), (1., 0.96)] {
                for note in 56..=74 {
                    let n = Note {
                        gate: None,
                        midi: note,
                        velocity: stroke,
                        colour: crate::synth::Colour::Pipe,
                        pan: 0.,
                        gain: 0.1,
                        rise: 0.13,
                        fall: 0.91,
                        tone: pressure,
                        delay: 0.,
                    };
                    pipe.excite(
                        &n,
                        &w,
                        Touch {
                            strike: pressure,
                            metal: pressure,
                            sustain: pressure,
                        },
                        &mut rng,
                    );
                    let mut peak = 0_f32;
                    let mut power = 0_f32;
                    let mut periods = 0;
                    let mut prev = 0.;
                    let samples = (rate * 0.7) as u32;
                    for s in 0..samples {
                        let mut frame = [0.; 2];
                        pipe.tick(&w, 1., &mut frame);
                        assert!(frame.iter().all(|x| x.is_finite()));
                        let v = frame[0];
                        peak = peak.max(v.abs());
                        if s > samples / 2 {
                            if v > 0. && prev <= 0. {
                                periods += 1;
                            }
                            power += v * v;
                        }
                        prev = v;
                    }
                    let wanted = 440. * 2.0_f32.powf((note as f32 - 69.) / 12.);
                    let rms = (power / (0.35 * rate)).sqrt();
                    let pitch = periods as f32 / 0.35;
                    assert!(
                        rms >= 0.002 && ((pitch / wanted) - 1.).abs() <= 0.019 && peak <= 0.22,
                        "{rate} {pressure:.1} {note} {pitch:.2}/{wanted:.2} {rms:.5} {peak:.4}"
                    );
                }
            }
        }
    }
}
