//! Finite one-shots. The PCM is part of the module, no decoding, allocation
//! or file access from the audio callback. No looping or clock in a sample.
mod breath;
#[cfg(test)]
mod live_onsets;
#[cfg(test)]
mod onsets;
use crate::oscillator::{Contact, Model, Oscillator};
use crate::{
    dsp::{Filter, Saturator},
    synth::{Frame, decay},
};
use std::f32::consts::PI;

#[derive(Clone, Copy, Default)]
pub struct Zone {
    pub index: u8,
    pub model: Model,
    pub bytes: &'static [u8],
    pub center: f32,
    pub gain: f32,
    pub layer: u8,
    pub contact: Contact,
    start: u32,
    phase_lead: f32,
    pub pressure: f32,
    pub wind_from: i32,
}
macro_rules! zone {
    ($id:literal,$file:literal,$center:expr,$gain:expr,$vel:expr,$cue:expr) => {
        Zone {
            index: $id,
            model: crate::oscillator::Model::Recording,
            bytes: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/bank/", $file)),
            center: $center,
            gain: $gain,
            layer: $vel,
            contact: crate::oscillator::Contact::NONE,
            start: $cue,
            phase_lead: 0.,
            pressure: 0.,
            wind_from: 0,
        }
    };
}
pub mod bank {
    use super::Zone;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/bank/zones.rs"));
}
pub(crate) use bank::*;
impl Zone {
    pub fn string(model: Model, contact: Contact) -> Self {
        Self {
            contact,
            ..Self::live(model)
        }
    }
    pub fn live(model: Model) -> Self {
        Self {
            model,
            center: 69.,
            gain: 1.,
            ..Self::default()
        }
    }
    /// Continue a single breath inside the recorded tone. Both the
    /// score and the audio reader see the same shorter playable span.
    fn after_attack(mut self, seconds: f32) -> Self {
        let skip = (self.rate() * seconds) as u32;
        // The legato entry is already an absolute position in the file.
        // Applying the attack cue again would skip part of the breath.
        debug_assert!(skip >= self.start && skip < self.start + self.frames() as u32);
        self.start = skip;
        self
    }
    fn cue_time(self, ratio: f32) -> f32 {
        self.skipped() / ratio
    }
    pub fn reinforcement(self, ratio: f32) -> Self {
        Self {
            phase_lead: self.cue_time(ratio),
            ..Self::live(Model::Sub)
        }
    }
    pub fn skipped(self) -> f32 {
        if self.start == 0 {
            0.
        } else {
            self.start as f32 / self.rate()
        }
    }
    fn frames(self) -> usize {
        // Four frames are reserved for cubic interpolation.
        (self.bytes.len() - 44) / 2 - 4 - self.start as usize
    }
    fn rate(self) -> f32 {
        u32::from_le_bytes(self.bytes[24..28].try_into().unwrap()) as f32
    }
}
pub fn nearest(pool: &[Zone], pitch: i32, hard: bool) -> Zone {
    sounding(pool, pitch, hard, 0., 0.)
}

// Rank one-shots after transposition. Keep the closest velocity layer
// unless it would end before the player's release. Include the final
// cosine taper and the small variation in key tuning.
pub fn sounding(pool: &[Zone], pitch: i32, hard: bool, seconds: f32, inside: f32) -> Zone {
    let layer = if hard { 2 } else { 1 };
    pool.iter()
        .copied()
        .map(|z| {
            if inside > 0. {
                z.after_attack(inside)
            } else {
                z
            }
        })
        .min_by_key(|z| {
            let cents = ((z.center - pitch as f32).abs() * 100.).round() as i32;
            let shortage = if seconds > 0. {
                let transposition = 2f32.powf((pitch as f32 + 0.016 - z.center) / 12.);
                let tape = z.frames() as f32 / z.rate();
                (seconds * transposition + 0.045 - tape).max(0.)
            } else {
                0.
            };
            cents
                + (shortage * 24000.) as i32
                + if z.layer != 0 && z.layer != layer {
                    180
                } else {
                    0
                }
        })
        .expect("non-empty sample zone")
}
#[derive(Default, Clone, Copy)]
pub struct Envelope {
    pub carrier: Model,
    pub blend: f32,
    pub attack: f32,
    pub gate: f32,
    pub release: f32,
    pub low: f32,
    pub high: f32,
    pub close: f32,
    pub resonance: f32,
    pub band: f32,
    pub drive: f32,
    pub relax: f32,
    pub bend: f32,
}
impl Envelope {
    pub fn bloom(&self) -> f32 {
        if self.relax == 0. {
            0.
        } else {
            // Couple loss of impact energy to the actual filter gesture.
            // A held key need not prolong the bright edge of the sound.
            0.012 + 0.75 * self.attack + 0.56 * self.close.min(0.32) + 0.026 * self.gate.min(0.92)
        }
    }
    pub fn drum(cutoff: f32, attack: f32, gate: f32, release: f32) -> Self {
        Self {
            attack,
            carrier: Model::Recording,
            blend: 0.,
            gate,
            release,
            low: cutoff,
            high: 0.,
            close: 0.02,
            resonance: 1.38,
            band: 0.,
            drive: 0.,
            relax: 0.,
            bend: 0.,
        }
    }
}
#[derive(Default, Clone, Copy)]
pub struct Event {
    pub zone: Zone,
    pub ratio: f32,
    pub level: f32,
    pub pan: f32,
    pub delay: f32,
    pub pitch: i32,
    pub env: Envelope,
}

impl Event {
    pub fn available(self) -> f32 {
        if self.zone.model == Model::Recording {
            self.zone.frames() as f32 / (self.zone.rate() * self.ratio)
        } else {
            self.env.gate + 7.4 * self.env.release
        }
    }
}

/// A second pickup position on the *same* recording. Its distance is
/// measured in periods of the source string. Retuning the recording thus
/// moves the notches with the note. Only the existing sample is read.
#[derive(Default, Clone, Copy)]
pub struct Pickup {
    pub even: f32,
    pub odd: f32,
    pub offset: usize,
    pub amount: f32,
    pub focus: f32,
    pub emphasis: f32,
    scale: f32,
}
impl Pickup {
    pub fn at(e: Event, c: crate::timbre::Colour) -> Self {
        if e.pitch == 0 || c.family == 0 || e.zone.model != Model::Recording {
            return Self::default();
        }
        // A sampled reed already contains both the hammer and a pickup.
        // Re-colour its *moving* partials after the nonlinear response.
        // The band follows the transposed reed. It carries no oscillator,
        // extra note, separate amplitude envelope or unbounded feedback.
        if WURLI.iter().any(|z| z.index == e.zone.index) {
            let (even, odd, mode, emphasis) = match c.family {
                1 => (0.19, 0.26, 1.97, -0.32),
                2 => (-1.09, 0.28, 2.04, 0.82),
                3 => (0.04, 2.69, 3.01, 1.53),
                4 => (0.49, -0.54, 2.8, 0.57),
                5 => (1.38, 0.38, 1.98, 0.97),
                _ => (-0.73, 1.72, 3.08, 0.92),
            };
            let hz = 440. * e.ratio * 2f32.powf((e.zone.center - 69.) / 12.);
            return Self {
                even: even * (1. + 0.22 * c.edge),
                odd: odd * (1. + 0.17 * c.point),
                focus: hz * (mode + 0.066 * c.point),
                emphasis: emphasis * (1. + 0.16 * c.brightness),
                ..Self::default()
            };
        }
        // The TX modulation has its own decaying sidebands. One broad
        // resonance follows a different partial for each registration.
        // A quiet, sustained tone remains after this first deflection.
        if FM.iter().any(|z| z.index == e.zone.index) {
            let (even, odd, mode, emphasis) = match c.family {
                1 => (0.26, -0.13, 2., -0.37),
                2 => (-0.87, 0.67, 3.94, 1.29),
                3 => (0.15, 1.13, 3.03, 0.77),
                4 => (0.89, -0.32, 2.06, 1.38),
                5 => (1.08, 0.44, 2.95, -0.58),
                _ => (-0.44, 1.03, 4.92, 1.19),
            };
            return Self {
                even: even * (1. + 0.27 * c.edge),
                odd: odd * (1. + 0.19 * c.point),
                focus: 440.
                    * e.ratio
                    * 2f32.powf((e.zone.center - 69.) / 12.)
                    * (mode + 0.07 * c.point),
                emphasis: emphasis * (1. + 0.18 * c.brightness),
                ..Self::default()
            };
        }
        if CLAVI.iter().any(|z| z.index == e.zone.index) {
            let (even, odd) = match c.family {
                1 => (0.22, 0.08),
                2 => (-0.62, 0.31),
                3 => (0.04, 0.91),
                4 => (0.41, -0.29),
                5 => (0.79, 0.24),
                _ => (-0.44, 0.72),
            };
            return Self {
                even: even * (1. + 0.32 * c.edge),
                odd: odd * (1. + 0.18 * c.point),
                ..Self::default()
            };
        }
        let period = e.zone.rate() / (440. * 2f32.powf((e.zone.center - 69.) / 12.));
        let (contact, gain) = match c.family {
            1 => (0.173, 0.45),
            2 => (0.115, -0.38),
            3 => (0.409, -0.51),
            4 => (0.287, 0.32),
            5 => (0.212, 0.54),
            _ => (0.075, -0.32),
        };
        let offset = (period * (contact + 0.047 * c.point)).round().max(1.) as usize;
        let amount = gain * if e.pitch < 47 { 0.38 } else { 1.0 };
        let angle = 2. * PI * offset as f32 / period;
        let scale = (1. + amount * amount + 2. * amount * angle.cos())
            .sqrt()
            .max(0.73)
            .recip();
        Self {
            offset,
            amount,
            scale,
            ..Self::default()
        }
    }
    #[inline]
    fn sense(self, raw: f32, pcm: &[u8], now: usize, t: f32) -> f32 {
        if self.offset == 0 || now <= self.offset {
            return raw;
        }
        let i = (now - self.offset) * 2;
        let a = i16::from_le_bytes([pcm[i], pcm[i + 1]]) as f32;
        let b = i16::from_le_bytes([pcm[i + 2], pcm[i + 3]]) as f32;
        let sensed = (raw + (a + t * (b - a)) * self.amount) * self.scale;
        // Let the second path enter smoothly, even for close-miked attacks.
        raw + (sensed - raw) * ((now - self.offset) as f32 / 32.).min(1.)
    }
}
#[derive(Clone, Copy, Default)]
struct Voice {
    breath: breath::Breath,
    pickup: Pickup,
    pending: crate::release::DamperTime,
    pickup_dc: f32,
    blend: f32,
    follow: f32,
    loss: f32,
    reed: Filter,
    reed_corner: f32,
    charge: f32,
    last: f32,
    settle: f32,
    couple: f32,
    data: &'static [u8],
    oscillator: Oscillator,
    prior: bool,
    position: f64,
    step: f64,
    bend: f32,
    settle_pitch: f32,
    delay: u32,
    rise: f32,
    transient: f32,
    body: f32,
    fall: f32,
    attack: f32,
    gate: u32,
    release: f32,
    end: u32,
    level: f32,
    pan: Frame,
    pitch: i32,
    low: f32,
    sweep: f32,
    close: f32,
    q: f32,
    band: f32,
    filter: Filter,
    preamp: Saturator,
}
impl Voice {
    fn onset(&self, rate: f32) -> crate::release::Onset {
        crate::release::Onset::note(self.pitch, self.delay as f32 / rate)
    }
    fn start(e: Event, rate: f32, pickup: Pickup) -> Self {
        let amp = e.env;
        let pan = e.pan.clamp(-0.94, 0.94);
        let freq = |hz: f32| (PI * hz.clamp(0., rate * 0.405) / rate).tan();
        let low = freq(amp.low);
        let high = freq(amp.low + amp.high);
        let lifetime = ((amp.gate + 7.4 * amp.release) * rate) as u32;
        let (data, step, end, mut oscillator) = if e.zone.model == Model::Recording {
            let step = e.zone.rate() as f64 / rate as f64 * e.ratio as f64;
            (
                &e.zone.bytes[(44 + 2 * e.zone.start as usize)..],
                step,
                lifetime.min((e.zone.frames() as f64 / step) as u32),
                if amp.blend > 0. {
                    let fundamental = e.ratio * 2f32.powf((e.zone.center - 69.) / 12.);
                    Oscillator::new(amp.carrier, fundamental, rate, pan, 0., Contact::NONE)
                } else {
                    Oscillator::default()
                },
            )
        } else {
            (
                &[][..],
                0.,
                lifetime,
                Oscillator::new(e.zone.model, e.ratio, rate, pan, amp.bend, e.zone.contact),
            )
        };
        if amp.blend > 0. && e.zone.start != 0 {
            oscillator.align(e.zone.cue_time(e.ratio) * rate);
        } else if e.zone.phase_lead > 0. {
            oscillator.align(e.zone.phase_lead * rate);
        }
        let (settle, couple) = if pickup.even == 0. {
            (0., 0.)
        } else {
            (
                decay(amp.close.clamp(0.065, 0.34), rate),
                crate::synth::pole(41., rate),
            )
        };
        Self {
            breath: breath::Breath::new(e, rate),
            data,
            pickup,
            pending: Default::default(),
            charge: 1.,
            last: 0.,
            pickup_dc: 0.,
            blend: amp.blend,
            follow: 0.,
            loss: if amp.blend > 0. {
                decay(
                    match amp.carrier {
                        Model::Rotor => 0.019,
                        Model::Pair => 0.093 + 0.29 * amp.gate.min(0.85),
                        _ => 0.059,
                    },
                    rate,
                )
            } else {
                0.
            },
            reed: Filter::default(),
            reed_corner: if pickup.focus > 0. {
                freq(pickup.focus)
            } else {
                0.
            },
            settle,
            couple,
            oscillator,
            end,
            prior: false,
            position: 1.,
            step,
            bend: if !data.is_empty() && amp.bend != 0. {
                2f32.powf(amp.bend / 12.) - 1.
            } else {
                0.
            },
            settle_pitch: if amp.bend != 0. {
                decay(0.029, rate)
            } else {
                0.
            },
            delay: (e.delay * rate) as u32,
            rise: 1.,
            transient: amp.relax,
            body: 1. - amp.relax,
            fall: if amp.relax == 0. {
                1.
            } else {
                decay(amp.bloom(), rate)
            },
            attack: decay(amp.attack.max(0.00005), rate),
            gate: (amp.gate * rate) as u32,
            release: decay(amp.release, rate),
            level: e.level * e.zone.gain * (1. + 0.18 * amp.drive),
            pan: [(1. - pan).sqrt(), (1. + pan).sqrt()],
            pitch: e.pitch,
            low,
            sweep: high - low,
            close: decay(amp.close, rate),
            q: amp.resonance,
            band: amp.band,
            filter: Filter::default(),
            preamp: Saturator::new(amp.drive, 0.),
        }
    }
    fn damp(&mut self, cut: f32, frames: u32) {
        self.gate = 0;
        self.release = self.release.min(cut);
        self.end = self.end.min(frames);
    }
    // Share one renderer across pool sizes. Inlining it forces the
    // browser to compile five copies on the first percussion downbeat.
    #[inline(never)]
    fn tick(&mut self, frame: &mut Frame, control: f32) {
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        self.pending.apply(&mut self.release);
        self.end -= 1;
        let (air, drift) = if self.breath.speed > 0. {
            self.breath.tick()
        } else {
            (1., 0.)
        };
        let x = if self.data.is_empty() {
            self.oscillator.tick()
        } else {
            let base = self.position as usize;
            // A sharpened wind pickup can consume a few extra source
            // frames. No reader may cross the interpolation guard.
            if base + 3 >= self.data.len() / 2 {
                self.end = 0;
                return;
            }
            let t = (self.position - base as f64) as f32;
            let span = &self.data[2 * base - 2..2 * base + 6];
            let [a, b, c, d] =
                std::array::from_fn(|i| i16::from_le_bytes([span[2 * i], span[2 * i + 1]]) as f32);
            let p = c - a;
            let x =
                b + 0.5 * t * (p + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)));
            if self.bend.abs() > 1.0e-5 || self.breath.speed > 0. {
                self.position += self.step * (1. + f64::from(self.bend + drift));
                self.bend *= self.settle_pitch;
            } else {
                self.position += self.step;
            }
            let x = self.pickup.sense(x, self.data, base, t) * (1. / 32768.);
            if self.blend > 0. {
                // The spectral body follows the actual recorded contact.
                // Silence cannot excite it. Both paths share the transposed
                // fundamental, the damper and all filtering downstream.
                self.follow = x.abs().max(self.follow * self.loss);
                let struck = 1.97 * self.follow * self.oscillator.tick();
                x + (struck - x) * self.blend
            } else {
                x
            }
        };
        let (low, band) =
            self.filter
                .split(x * air, (self.low + control * self.sweep) * air, self.q);
        let mut yl = low + self.band * (band - low);
        if self.pickup.even != 0. {
            // Quadratic and cubic displacement, integrated over the
            // sample interval. The two polarities need not match. Remove
            // rectified DC before amplification, not from the master bus.
            let a = self.last;
            let b = yl / (1. + 0.79 * yl * yl).sqrt();
            let second = (a * a + a * b + b * b) * (1. / 3.);
            self.pickup_dc += (second - self.pickup_dc) * self.couple;
            let third = (a + b) * (a * a + b * b) * 0.25;
            self.last = b;
            let strength = 0.54 + 0.89 * self.charge;
            let even = self.pickup.even * (second - self.pickup_dc);
            let odd = self.pickup.odd * (0.165 * (a + b) - third);
            yl = (a + b) * 0.5 + strength * (even + odd);
            if self.reed_corner > 0. {
                // A constant-peak band. The initial deflection excites it
                // more strongly than the returning tail. Stay linear as
                // the hammer leaves the reed.
                let band = self.reed.split(yl, self.reed_corner, 0.29).1 * 0.29;
                yl += self.pickup.emphasis * band * (0.42 + 0.81 * self.charge);
            }
            self.charge *= self.settle;
        }
        self.sweep *= self.close;
        if self.gate == 0 {
            self.level *= self.release;
        } else {
            self.gate -= 1;
        }
        let y = self.preamp.run(yl)
            * self.level
            * (1. - self.rise)
            * (self.body + self.transient)
            * (self.end as f32 / 64.).min(1.);
        self.transient *= self.fall;
        self.rise *= self.attack;
        frame[0] += self.pan[0] * y;
        frame[1] += self.pan[1] * y;
    }
}

pub struct Pool<const N: usize> {
    voices: [Voice; N],
    used: usize,
    stop_after: u32,
    stop_mul: f32,
    stop_tail: u32,
}
impl<const N: usize> Default for Pool<N> {
    fn default() -> Self {
        Self {
            voices: [Voice::default(); N],
            used: 0,
            stop_after: 0,
            stop_mul: 1.,
            stop_tail: 0,
        }
    }
}
impl<const N: usize> Pool<N> {
    pub fn hit(&mut self, event: Event, rate: f32, pickup: Pickup) -> bool {
        debug_assert!(self.used < N, "full pool of {N}");
        #[cfg(test)]
        assert!(self.used < N, "exhausted pool of {N}");
        if self.used < N {
            let mut next = Voice::start(event, rate, pickup);
            if event.zone.wind_from > 0
                && let Some(old) = self.voices[..self.used]
                    .iter()
                    .filter(|v| v.pitch == event.zone.wind_from && v.breath.speed > 0.)
                    .max_by(|a, b| a.level.total_cmp(&b.level))
            {
                next.breath.join(old.breath, next.delay);
            }
            self.voices[self.used] = next;
            self.used += 1;
            true
        } else {
            false
        }
    }
    // A closed hat silences the open one at its actual onset. A single
    // deadline per pool suffices: the latest micro-offset is shorter
    // than even the shortest supported grid interval. Old-voice flags
    // follow the voice if the pool swaps a slot during its release.
    pub fn choke_after(&mut self, delay: f32, tau: f32, rate: f32) {
        if self.used == 0 {
            return;
        }
        debug_assert_eq!(self.stop_after, 0);
        self.stop_after = (rate * delay) as u32;
        self.stop_mul = decay(tau, rate);
        self.stop_tail = (7.4 * tau * rate) as u32;
        for v in &mut self.voices[..self.used] {
            v.prior = true;
        }
        if self.stop_after == 0 {
            self.stop_prior();
        }
    }
    fn stop_prior(&mut self) {
        for v in &mut self.voices[..self.used] {
            if v.prior {
                v.prior = false;
                if v.delay > 0 {
                    v.level = 0.;
                    v.delay = 0;
                    v.end = 1;
                }
                v.damp(self.stop_mul, self.stop_tail);
            }
        }
    }
    pub fn len(&self) -> usize {
        self.used
    }
    pub fn arrivals(
        &self,
        old: usize,
        rate: f32,
    ) -> impl Iterator<Item = crate::release::Onset> + Clone + '_ {
        self.voices[old..self.used]
            .iter()
            .map(move |v| v.onset(rate))
    }
    /// Hit appends to the pool. Until the next sample, the prefix is the
    /// retiring hand and the suffix is the whole new voicing. This includes
    /// its rolled entry times and any stop sounding in a different octave.
    pub fn handoff(
        &mut self,
        old: usize,
        priority: impl Iterator<Item = crate::release::Onset> + Clone,
        rate: f32,
    ) -> u32 {
        let (prior, new) = self.voices[..self.used].split_at_mut(old);
        let arrivals = new.iter().map(|v| v.onset(rate)).chain(priority);
        let mut stopped = 0;
        for v in prior {
            // Resolve the whole gesture once. Neither a second register
            // nor a later neighbour should count the same release twice.
            let due = arrivals
                .clone()
                .filter_map(|onset| {
                    let tau = onset.against(v.pitch)?;
                    Some((onset.after(rate).saturating_sub(v.delay), tau))
                })
                .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
            if let Some((delay, tau)) = due {
                let release = decay(tau, rate);
                if v.end > delay
                    && (v.gate > delay || v.release > release)
                    && v.pending.schedule(delay, release)
                {
                    v.gate = v.gate.min(delay);
                    v.end = v.end.min(delay + (rate * tau * 7.4) as u32);
                    stopped += 1;
                }
            }
        }
        stopped
    }
    pub fn choke(&mut self, allow: u16, tau: f32, rate: f32) {
        if self.used == 0 {
            return;
        }
        let cut = decay(tau, rate);
        for voice in &mut self.voices[..self.used] {
            if allow & crate::harmony::bit(voice.pitch) == 0 {
                voice.damp(cut, (7.4 * tau * rate) as u32);
            }
        }
    }
    #[inline]
    pub fn sum(&mut self, control: f32) -> Frame {
        let mut frame = [0.; 2];
        let mut i = 0;
        while i < self.used {
            self.voices[i].tick(&mut frame, control);
            if self.voices[i].end == 0 {
                self.used -= 1;
                self.voices.swap(i, self.used);
            } else {
                i += 1;
            }
        }
        if self.stop_after != 0 {
            self.stop_after -= 1;
            if self.stop_after == 0 {
                self.stop_prior();
            }
        }
        frame
    }
}

#[cfg(test)]
impl<const N: usize> Pool<N> {
    // Exact lifetime without interpolation, for long polyphony stress tests.
    pub fn elapse(&mut self, frames: u32) -> usize {
        let peak = self.used;
        if self.stop_after > 0 {
            let wait = frames.min(self.stop_after);
            self.consume(wait);
            self.stop_after -= wait;
            if self.stop_after == 0 {
                self.stop_prior();
            }
            let _ = self.consume(frames - wait);
            return peak;
        }
        self.consume(frames)
    }
    fn consume(&mut self, frames: u32) -> usize {
        let peak = self.used;
        for n in &mut self.voices[..peak] {
            n.end = n.end.saturating_sub(frames.saturating_sub(n.delay));
            n.delay = n.delay.saturating_sub(frames);
        }
        let mut slot = 0;
        while slot < self.used {
            if self.voices[slot].end == 0 {
                self.used -= 1;
                self.voices.swap(slot, self.used);
            } else {
                slot += 1;
            }
        }
        peak
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn single_notes_end_at_every_supported_device_rate() {
        for rate in [44100., 48000., 96000.] {
            for set in [
                REED, DRAWBAR, ORGAN, CLAVI, FM, WURLI, NINE, EIGHT, CLOSED, OPEN, HAND, RIM, SKIN,
                HAT, LOOSE, CONGA, SHAKER, SOFT, FINGER, FINGER_B, GUITAR, FELT, UPRIGHT, DRUM,
                FRAME, BONGO, LOG, BACKBEAT, MALLETS, GRAND, HARP, CLEAN,
            ] {
                for &zone in set {
                    assert_eq!(&zone.bytes[0..4], b"RIFF");
                    assert_eq!(&zone.bytes[36..40], b"data");
                    let mut pool = Pool::<2>::default();
                    pool.hit(
                        Event {
                            zone,
                            ratio: 1.17,
                            level: 0.4,
                            pan: 0.37,
                            delay: 0.0008,
                            env: Envelope::drum(12000., 0.0005, 1.4, 0.05),
                            pitch: 0,
                        },
                        rate,
                        Default::default(),
                    );
                    let first = pool.voices[0].delay;
                    let length = first + pool.voices[0].end;
                    let mut power = [0f32; 2];
                    for i in 0..length {
                        let pair = pool.sum(0.81);
                        assert!(pair.iter().all(|x| x.is_finite() && x.abs() < 2.));
                        if i <= first {
                            assert_eq!(pair, [0.; 2]);
                        }
                        for j in 0..2 {
                            power[j] += pair[j] * pair[j];
                        }
                    }
                    assert_eq!(pool.used, 0);
                    assert!(power[1] > power[0] && power[0] > 0.);
                    assert_eq!(pool.sum(1.), [0.; 2]);
                }
            }
        }
    }

    #[test]
    fn a_delayed_replacement_chokes_on_its_first_frame_only() {
        for rate in [44100., 48000., 96000., 192000.] {
            for wait in [0., 0.00357, 0.0112] {
                let hit = Event {
                    zone: REED[0],
                    pitch: 1,
                    ratio: 1.,
                    level: 0.5,
                    env: Envelope::drum(4000., 0.001, 0.45, 0.12),
                    ..Default::default()
                };
                let mut pool = Pool::<3>::default();
                let mut uncut = Pool::<1>::default();
                pool.hit(hit, rate, Default::default());
                uncut.hit(hit, rate, Default::default());
                for _ in 0..896 {
                    assert_eq!(pool.sum(1.), uncut.sum(1.));
                }
                pool.choke_after(wait, 0.004, rate);
                pool.hit(Event { delay: wait, ..hit }, rate, Default::default());
                let delay = pool.voices[1].delay;
                for _ in 0..delay {
                    assert_eq!(pool.sum(1.), uncut.sum(1.));
                }
                assert_eq!(pool.voices[0].gate, 0);
                assert_eq!(pool.voices[1].delay, 0);
                let gate = pool.voices[1].gate;
                let n = pool.voices[0].end;
                assert!(gate > n && n > 100);
                let mut first = 0.;
                for i in 0..n {
                    let x = pool.sum(1.);
                    if i == 0 {
                        first = x[0];
                    }
                }
                // The new attack starts at zero. The outgoing sample must
                // take exactly one exponential release step, independent of level.
                let expected = uncut.sum(1.)[0] * decay(0.004, rate);
                assert!(
                    (first - expected).abs() < 1e-6,
                    "{first} {expected} at {rate}"
                );
                assert_eq!(pool.used, 1);
                assert_eq!(pool.voices[0].gate, gate - n);
            }
        }
    }

    #[test]
    fn new_bass_chokes_only_unrelated_pitches() {
        let mut pool = Pool::<2>::default();
        for pitch in [1, 2] {
            pool.hit(
                Event {
                    zone: WURLI[0],
                    pitch,
                    ratio: 1.,
                    level: 0.45,
                    env: Envelope::drum(4000., 0.001, 0.45, 0.1),
                    ..Default::default()
                },
                48000.,
                Default::default(),
            );
        }
        for _ in 0..128 {
            pool.sum(1.);
        }
        let life = pool.voices[0].end;
        pool.choke(crate::harmony::bit(1), 0.004, 48000.);
        assert_eq!(pool.voices[0].end, life);
        assert_eq!(pool.voices[1].gate, 0);
        for _ in 0..1600 {
            pool.sum(1.);
        }
        assert_eq!(pool.used, 1);
        assert_eq!(pool.voices[0].pitch, 1);
    }
}

#[cfg(test)]
mod handoff {
    use super::*;
    #[test]
    fn only_prior_notes_yield_and_rolled_attacks_have_independent_deadlines() {
        let mut pool = Pool::<8>::default();
        let rate = 48000.;
        let hit = |pitch, delay| Event {
            zone: WURLI[5],
            pitch,
            delay,
            ratio: 1.,
            level: 0.13,
            pan: 0.,
            env: Envelope::drum(2900., 0.001, 0.54, 0.13),
        };
        for pitch in [60, 67, 72] {
            pool.hit(hit(pitch, 0.), rate, Default::default());
        }
        let old = pool.len();
        for (pitch, delay) in [(67, 0.043), (60, 0.017), (67, 0.032), (61, 0.023)] {
            pool.hit(hit(pitch, delay), rate, Default::default());
        }
        assert_eq!(pool.handoff(old, std::iter::empty(), rate), 2);
        let v = pool.voices;
        assert!(v[0].gate.abs_diff(384) <= 1);
        assert!(v[1].gate.abs_diff(1104) <= 1);
        for n in &v[2..pool.used] {
            assert_eq!(n.gate, 25920);
        }
    }

    #[test]
    fn sampled_carriers_require_contact_and_share_the_actual_gate() {
        for carrier in [Model::Rotor, Model::Square, Model::Pair] {
            let rate = 48000.;
            let event = Event {
                zone: FM[4],
                pitch: 60,
                ratio: 1.,
                level: 0.21,
                env: Envelope {
                    carrier,
                    blend: 0.87,
                    relax: 0.7,
                    ..Envelope::drum(2650., 0.005, 0.11, 0.023)
                },
                ..Default::default()
            };
            let tone = crate::timbre::Colour {
                family: 4,
                ..Default::default()
            };
            let mut voice = Voice::start(event, rate, Pickup::at(event, tone));
            let mut muted = Voice::start(event, rate, Pickup::at(event, tone));
            muted.data = &[0; 16384];
            let mut power = 0.;
            for _ in 0..4800 {
                let mut signal = [0.; 2];
                muted.tick(&mut signal, 0.75);
                assert_eq!(signal, [0.; 2]);
                voice.tick(&mut signal, 0.75);
                power += signal[0].powi(2);
            }
            assert!(power > 0.1 && power < 150.);
            assert_eq!(voice.gate, (event.env.gate * rate) as u32 - 4800);
            assert_eq!(voice.gate, muted.gate);
        }
    }

    #[test]
    fn reed_colour_follows_the_key_and_changes_the_harmonic_balance() {
        let rate = 48000.;
        let zone = WURLI[7];
        let hz = 440. * 2f32.powf((zone.center - 69.) / 12.);
        let event = Event {
            zone,
            pitch: 66,
            ratio: 1.,
            level: 0.36,
            env: Envelope::drum(5300., 0.002, 0.54, 0.13),
            ..Default::default()
        };
        let [soft, hollow, close] = [1, 3, 5].map(|family| {
            let tone = crate::timbre::Colour {
                family,
                ..Default::default()
            };
            let pickup = Pickup::at(event, tone);
            let octave = Pickup::at(
                Event {
                    ratio: 2.,
                    pitch: 78,
                    ..event
                },
                tone,
            );
            assert!((2. * pickup.focus - octave.focus).abs() < 0.01);
            let mut v = Voice::start(event, rate, pickup);
            let mut energy = [[0.; 2]; 3];
            for i in 0..9600 {
                let mut out = [0.; 2];
                v.tick(&mut out, 1.);
                assert!(out[0].abs() < 0.9);
                if i < 960 {
                    continue;
                }
                for (h, partial) in energy.iter_mut().enumerate() {
                    let angle = 2. * PI * hz * i as f32 / rate * (h + 1) as f32;
                    let (s, c) = angle.sin_cos();
                    partial[0] += out[0] * s;
                    partial[1] += out[0] * c;
                }
            }
            let [base, second, third] = energy.map(|[a, b]| a.hypot(b));
            assert!(base > 80.);
            [second / base, third / base]
        });
        println!("reed partials H2,H3 over H1: {soft:?} {hollow:?} {close:?}");
        assert!(close[0] > soft[0] && close[0] > hollow[0]);
        assert!(hollow[1] > soft[1] && hollow[1] > close[1]);
    }

    #[test]
    fn retiring_a_key_respects_delay_and_other_registers() {
        let mut pool = Pool::<4>::default();
        for pitch in [60, 61, 64, 72] {
            let e = Event {
                zone: WURLI[0],
                pitch,
                ratio: 1.,
                level: 0.4,
                env: Envelope::drum(2900., 0.001, 0.54, 0.13),
                ..Default::default()
            };
            assert!(pool.hit(e, 48000., Default::default()));
        }
        let mut expected = pool.voices;
        let hit = crate::release::Onset::note(60, 0.016);
        assert_eq!(pool.handoff(pool.len(), std::iter::once(hit), 48000.), 2);
        let wait = hit.after(48000.);
        for _ in 0..wait {
            let mut original = [0.; 2];
            for v in &mut expected {
                v.tick(&mut original, 1.);
            }
            assert_eq!(pool.sum(1.), original)
        }
        for _ in 0..4800 {
            pool.sum(1.);
        }
        for (i, v) in pool.voices.iter().enumerate() {
            assert_eq!(v.gate == 0, i < 2);
            assert_eq!(v.level < 0.1, i < 2);
        }
    }
}

#[test]
fn a_contact_moves_the_reader_and_both_bass_oscillators_at_the_transposed_rate() {
    let zone = UPRIGHT[3];
    let mut whole = zone;
    whole.start = 0;
    assert!(zone.skipped() > 0.01);
    for rate in [44100., 48000., 96000.] {
        for ratio in [0.84, 1., 1.19] {
            let env = Envelope {
                carrier: Model::Square,
                blend: 0.28,
                ..Envelope::drum(720., 0.002, 0.35, 0.072)
            };
            let event = Event {
                zone,
                env,
                ratio,
                ..Default::default()
            };
            let uncut = Event {
                zone: whole,
                ..event
            };
            let advance = zone.skipped() / ratio;
            assert!((uncut.available() - event.available() - advance).abs() < 1e-6);
            let start = |e| Voice::start(e, rate, Pickup::default());
            let read = start(event);
            assert_eq!(
                read.data.as_ptr(),
                whole.bytes[44 + 2 * zone.start as usize..].as_ptr()
            );
            let sub = |z: Zone| Event {
                zone: z.reinforcement(ratio),
                ratio: ratio * 2f32.powf((zone.center - 69.) / 12.),
                env: Envelope::drum(143., 0.032, 0.35, 0.07),
                ..event
            };
            for (x, y) in [(uncut, event), (sub(whole), sub(zone))] {
                let mut reference = start(x).oscillator;
                let mut aligned = start(y).oscillator;
                reference.align(advance * rate);
                for _ in 0..64 {
                    assert_eq!(reference.tick(), aligned.tick());
                }
            }
        }
    }
}

#[test]
fn a_connected_wind_note_already_starts_inside_the_recording() {
    let source = TENOR.iter().copied().max_by_key(|z| z.start).unwrap();
    assert!(source.skipped() > 0.035);
    let zone = sounding(&[source], 58, false, 0.35, 0.14);
    assert!((zone.skipped() - 0.14).abs() < 1. / zone.rate());
}
