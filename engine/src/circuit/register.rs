//! Articulation for measured, sustained and displaced parts. All sources
//! take their gates, ownership, seat and metering from the same rack.
use super::{Hands, Rack, rate};
use crate::{
    development::Ground,
    instruments::{Strike, club::Patch},
    oscillator::{Contact, Model},
    sampler::{self, Envelope, Event, Zone},
};

impl Hands {
    // Each finger excites one tuned reed. Its overtones settle before
    // the damper closes. No extra key attack, strum delay or random draw.
    pub(super) fn chord_key(&self, n: Strike, delay: f32, rack: &mut Rack) {
        let zone = sampler::sounding(sampler::WURLI, n.pitch, n.velocity > 0.74, n.seconds, 0.);
        rack.sound(
            7,
            n.pitch,
            Event {
                zone,
                ratio: rate(n.pitch as f32, zone),
                delay,
                pitch: n.pitch,
                level: n.level,
                pan: n.pan,
                env: Envelope {
                    attack: 0.003,
                    gate: n.seconds,
                    release: 0.156,
                    low: 1190. + 715. * n.colour,
                    high: 3480. + 2080. * n.colour,
                    close: 0.142,
                    resonance: 1.27,
                    drive: 0.38,
                    relax: 0.12,
                    ..Default::default()
                },
            },
        );
    }
    pub(super) fn foundation(
        &self,
        n: Strike,
        patch: crate::instruments::club::Low,
        rack: &mut Rack,
    ) {
        use crate::instruments::club::Low;
        if self.ground == Ground::Pedal {
            self.pedal_bass(n, patch, rack);
            return;
        }
        let ratio = 2f32.powf((n.pitch - 69) as f32 / 12.);
        let model = if patch == Low::Square {
            Model::Square
        } else {
            Model::Sub
        };
        // A sustained fundamental stays on centre. Its upper partials
        // can bloom well after the drum transient, in the same breath.
        let mut e = Event {
            zone: Zone::live(model),
            ratio,
            pan: 0.,
            pitch: n.pitch,
            level: n.level * 1.27,
            delay: self.offset[4] + 0.0005,
            env: Envelope {
                attack: 0.022,
                gate: n.seconds,
                release: 0.18,
                low: 203.,
                high: 150. * n.velocity,
                close: 0.43,
                resonance: 1.12,
                drive: 0.47,
                relax: 0.16,
                ..Default::default()
            },
        };
        rack.sound(4, n.pitch, e);
        if patch == Low::Hollow {
            let zone = sampler::nearest(sampler::DRAWBAR, n.pitch, false);
            let mut strike = e;
            strike.zone = zone;
            strike.ratio = rate(n.pitch as f32, zone);
            strike.level *= 0.48;
            strike.env.high = 390.;
            strike.env.gate = n.seconds.min(0.22);
            strike.env.relax = 0.42;
            rack.sound(4, n.pitch, strike);
        }
        e.zone = Zone::live(Model::Swell);
        e.level *= if patch == Low::Sub { 0.41 } else { 0.31 };
        e.env.attack = 0.19;
        e.env.relax = 0.35;
        e.env.close = 0.82;
        e.env.high = 280. + 470. * n.colour;
        e.env.release = 0.245;
        e.env.band = 0.32;
        e.env.low = 294.;
        e.pan = -0.31;
        rack.bloom(4, n.pitch, e);
    }

    fn pedal_bass(&self, n: Strike, patch: crate::instruments::club::Low, rack: &mut Rack) {
        use crate::instruments::club::Low;
        let held = n.mark.units > 32;
        let mut e = Event {
            zone: Zone::live(Model::Stopped),
            pitch: n.pitch,
            ratio: 2f32.powf((n.pitch - 69) as f32 / 12.),
            level: n.level * 1.24,
            pan: 0.,
            delay: self.offset[4] + 0.0015,
            env: Envelope {
                attack: if held { 0.14 } else { 0.010 },
                gate: n.seconds,
                release: if held { 0.14 } else { 0.061 },
                low: 124.,
                high: 110.,
                close: 0.13,
                drive: 0.3,
                relax: if held { 0.12 } else { 0.5 },
                resonance: 1.21,
                bend: if held { 0. } else { -0.42 },
                ..Default::default()
            },
        };
        rack.sound(4, n.pitch, e);
        // The plucked upper modes fall away first; do not hold a
        // second organ-like waveform under the sub for the whole gate.
        let edge = match patch {
            Low::Sub => 0.7,
            Low::Square => 1.,
            _ => 0.87,
        };
        e.zone = Zone::live(Model::Cavity);
        e.level *= if held {
            0.24
        } else {
            0.85 * edge * (0.35 + 0.87 * n.colour)
        };
        e.pan = n.pan;
        e.delay += 0.0017;
        e.env = Envelope {
            attack: if held { 0.128 } else { 0.0054 },
            gate: n.seconds.min(0.143),
            release: 0.038,
            low: 112. + 32. * n.colour,
            high: 486. + 113. * edge,
            close: 0.047,
            relax: 0.77,
            band: 0.08,
            resonance: 0.72,
            drive: 0.41,
            bend: if held { 0. } else { 0.63 * n.colour },
            ..Default::default()
        };
        rack.sound(4, n.pitch, e);
    }

    /// A single bow contact softens into two slowly separating ranks.
    /// The contact is finite. The ranks carry the exact written time.
    pub(super) fn stroke(&self, n: Strike, rack: &mut Rack) {
        let fall = 0.27 + 0.11 * n.colour;
        let zone = sampler::nearest(sampler::ENSEMBLE, n.pitch, false);
        let mut e = Event {
            zone,
            pitch: n.pitch,
            ratio: rate(n.pitch as f32, zone),
            delay: self.offset[5],
            level: n.level * 0.79,
            pan: n.pan * 0.76,
            env: Envelope {
                attack: 0.17,
                gate: n.seconds.min(0.69),
                release: 0.24,
                low: 1320.,
                high: 1410. * n.colour,
                close: 0.54,
                resonance: 1.21,
                drive: 0.25,
                ..Default::default()
            },
        };
        rack.sound(7, n.pitch, e);
        e.zone = Zone::live(Model::Ensemble);
        e.ratio = 2f32.powf((n.pitch - 69) as f32 / 12.);
        e.env.attack = 0.29;
        e.env.release = fall;
        e.env.gate = n.seconds;
        e.env.low = 820. + 3050. * n.colour * n.colour;
        e.env.high = 1080. * n.colour;
        e.env.close = 0.59;
        e.env.band = 0.18;
        e.env.drive = 0.40 + 0.40 * n.colour;
        e.level = n.level;
        e.pan = n.pan;
        rack.bloom(7, n.pitch, e);
        e.ratio *= 1. + 0.004 * n.pan;
        e.pan = -n.pan;
        e.delay += 0.029;
        e.env.attack = 0.38;
        e.env.low *= 1.16;
        e.level *= 0.74;
        rack.bloom(7, n.pitch, e);
    }

    // Both components describe the same strike. There is a common
    // moving contact point, with different projection to each side.
    fn course(&self, n: Strike, hz: f32, soft: bool, mut event: Event, row: u8, rack: &mut Rack) {
        use crate::rhythm::Art;
        let edge = n.colour;
        let force = n.velocity;
        let model = match self.tone {
            2 | 4 | 8 => Model::Fingerboard,
            _ if soft => Model::Bridge,
            _ => Model::Plectrum,
        };
        let high = n.mark.art == Art::Harmonic;
        let position = [0.22, 0.155, 0.35, 0.40, 0.25, 0.31, 0.11, 0.17, 0.29][self.tone as usize];
        let contact = Contact {
            point: (position + 0.061 * n.pan + 0.055 * (0.82 - force) - 0.076 * edge)
                .clamp(0.115, 0.43),
            force,
            edge,
            phase: 1.83 + 1.97 * force - 2.1 * n.pan,
        };
        let dark = if model == Model::Fingerboard {
            0.71
        } else {
            1.
        };
        event.zone = Zone::string(model, contact);
        event.level *= if high { 1.04 } else { 1.18 };
        event.pan = -0.44 + n.pan * 1.03;
        event.env = Envelope {
            attack: 0.0038 + 0.011 * (1. - force).max(0.),
            gate: n.seconds,
            release: if n.mark.art == Art::Short {
                0.018
            } else {
                0.18 + 0.098 * (1. - force).max(0.)
            },
            low: hz * (2.47 + 1.64 * edge),
            high: (1540. + 6200. * edge) * dark,
            close: 0.082 + 0.073 * edge,
            resonance: 0.76 + 0.14 * edge,
            drive: 0.21 + 0.24 * edge,
            relax: 0.06,
            ..Default::default()
        };
        rack.sound(row, n.pitch, event);
        let second = Contact {
            point: (contact.point + 0.058 + 0.028 * n.pan).min(0.49),
            phase: contact.phase + 1.08 + 0.33 * edge,
            edge: if high { 0.81 } else { (edge * 1.11).min(1.) },
            ..contact
        };
        event.zone = Zone::string(model, second);
        event.pan = 0.63 + n.pan * 0.86;
        event.ratio *= 1.0029 + 0.0024 * edge + 0.0012 * n.pan;
        event.level *= 0.9;
        event.delay += (0.32 + 0.13 * edge) / hz;
        event.env.attack *= 1.87;
        event.env.high *= 0.78;
        rack.sound(row, n.pitch, event);
    }

    pub(super) fn register(
        &self,
        n: Strike,
        patch: Patch,
        other: bool,
        from: i32,
        rack: &mut Rack,
    ) -> bool {
        use Patch::*;
        let row = if other { 6 } else { 5 };
        let t = n.colour;
        let hz = 440. * 2f32.powf((n.pitch - 69) as f32 / 12.);
        let gap = (from - n.pitch).clamp(-7, 7) as f32;
        let legato = from != 0 && (from - n.pitch).abs() <= 7;
        let register = (n.pitch as f32 - 55.).max(0.) / 24.;
        let mut event = Event {
            delay: self.offset[row],
            pitch: n.pitch,
            level: n.level,
            pan: n.pan,
            ratio: hz / 440.,
            ..Default::default()
        };
        if legato && !other {
            rack.slot.h.legato_from = from as f32;
        }
        match patch {
            Pearl | FeltPulse => {
                let soft = patch == FeltPulse;
                let broken = if other {
                    self.figure_ground
                } else {
                    self.keys_ground
                } == Ground::Pedal;
                if broken && n.mark.art == crate::rhythm::Art::Damped {
                    // The exposed answer is all rounded finger and
                    // fundamental, played one register above the pedal.
                    event.zone = Zone::live(Model::Purl);
                    event.env = Envelope {
                        attack: 0.010,
                        gate: n.seconds,
                        release: 0.164,
                        low: 0.88 * hz,
                        high: hz * 0.97,
                        close: 0.12,
                        drive: 0.21,
                        relax: 0.42,
                        resonance: 1.04,
                        ..Default::default()
                    };
                } else if broken {
                    self.course(n, hz, soft, event, row as u8, rack);
                    return true;
                } else {
                    event.zone = Zone::live(if soft { Model::Purl } else { Model::Pluck });
                    event.level *= 1.32;
                    event.env = Envelope {
                        attack: if soft { 0.0043 } else { 0.0024 },
                        gate: n.seconds,
                        release: 0.068,
                        relax: 0.84,
                        low: hz * (1.45 + 0.86 * t),
                        high: (1700. + 2870. * t + 1.82 * hz) * if soft { 0.94 } else { 1.04 },
                        close: 0.044,
                        resonance: 0.97 + 0.24 * register,
                        drive: 0.35 + 0.18 * n.velocity,
                        bend: if soft { 0.14 } else { 0.083 },
                        ..Default::default()
                    };
                }
            }
            Tenor | Harmon => {
                let reed = patch == Tenor;
                let set = if reed {
                    sampler::TENOR
                } else {
                    sampler::HARMON
                };
                let hard = n.velocity > 0.84 && n.seconds > 0.14;
                let inside = if legato { 0.12 + 0.042 * t } else { 0. };
                event.zone = sampler::sounding(set, n.pitch, hard, n.seconds + 0.05, inside);
                event.zone.pressure = n.velocity;
                if legato {
                    event.zone.wind_from = from;
                    rack.slot.h.wind_from = from as f32;
                }
                if let Some((c, sr)) = &mut rack.live {
                    c.riff.choke_after(
                        event.delay + 0.006,
                        if legato { 0.021 } else { 0.027 },
                        *sr,
                    );
                }
                event.ratio = rate(n.pitch as f32, event.zone);
                event.level *= if reed { 1.14 } else { 1.03 };
                if n.seconds < 0.23 && !legato {
                    event.level *= 1.13;
                }
                event.env = Envelope {
                    attack: if legato { 0.013 } else { 0.008 },
                    gate: n.seconds,
                    release: if n.seconds > 0.38 { 0.116 } else { 0.094 },
                    low: if reed {
                        1380. + 1470. * t
                    } else {
                        1580. + 1240. * t
                    },
                    high: 1160. + 2130. * n.velocity,
                    bend: if legato {
                        0.058 * gap
                    } else {
                        -0.16 - 0.22 * (1. - t)
                    },
                    close: 0.19,
                    resonance: 1.43,
                    drive: 0.18,
                    band: 0.035,
                    relax: 0.08,
                    ..Default::default()
                };
            }
            Breath | RoundHorn | Brass | Choir => {
                let reed = matches!(patch, Brass | RoundHorn);
                let long = n.seconds.min(1.);
                let floor = self.figure_ground == Ground::Pedal && other;
                let dark = if floor { 0.54 + 0.14 * t } else { 0.62 };
                let bend = if legato {
                    0.16 * gap
                } else {
                    -0.21 - 0.2 * (1. - t)
                };
                let envelope = Envelope {
                    attack: if floor {
                        0.086 + 0.027 * long
                    } else if legato {
                        0.006
                    } else {
                        0.009 + 0.029 * long
                    },
                    gate: n.seconds,
                    release: 0.092 + 0.128 * long,
                    low: hz * 1.23 + 175. + if floor { 394. * t } else { 440. * t },
                    high: dark * (1050. + if floor { 1840. } else { 2580. } * t),
                    close: 0.23 + 0.36 * long,
                    resonance: 1.25,
                    band: 0.027,
                    drive: 0.33 + 0.13 * t,
                    relax: 0.18,
                    bend,
                    ..Default::default()
                };
                // The two ranks belong to one breath. The distant one
                // blooms after the direct attack and drifts a few cents.
                event.zone = Zone::live(match patch {
                    Choir => Model::Unison,
                    Brass | RoundHorn => Model::Horn,
                    _ => Model::Swell,
                });
                if patch == Choir {
                    event.level *= if floor { 0.71 + 0.48 * t } else { 0.96 };
                } else if patch == Brass && !other && self.keys_ground == Ground::Figure {
                    // Give both ranks one seat for the whole phrase, including
                    // notes that fall between two plucks.
                    event.level *= 0.53;
                } else if reed {
                    event.level *= 0.93;
                } else {
                    event.level *= 1.05;
                }
                event.env = envelope;
                if patch == RoundHorn {
                    event.env.high *= 0.64;
                    event.env.close *= 1.23;
                    event.env.attack *= 1.27;
                } else if patch == Choir && floor {
                    event.env.attack += 0.035 * (1. - t);
                    event.env.low *= 0.69 + 0.57 * t;
                    event.env.high *= 0.45 + 0.92 * t;
                    event.env.drive *= 1.31;
                    event.env.resonance = 1.05;
                }
                event.pan -= if floor { 0.49 } else { 0.27 };
                rack.sound(row as u8, n.pitch, event);
                event.pan += if floor { 1.18 } else { 0.79 };
                event.delay += 0.007 + 0.006 * long;
                event.ratio *= 1.003;
                event.level *= if patch == Choir { 0.69 } else { 0.48 };
                event.env.attack *= 1.65;
                event.env.high *= 0.59;
                event.env.bend *= 0.59;
                rack.bloom(row as u8, n.pitch, event);
                return true;
            }
            _ => return false,
        }
        rack.sound(row as u8, n.pitch, event);
        true
    }
}

/// Sustain reflected from the two ends of the string. The quadrature
/// component is added with opposite signs, leaving the direct mono sum
/// intact. Only the string bus drives it, never the kick or the sub.
#[derive(Default)]
pub(super) struct Field {
    band: [crate::dsp::Filter; 3],
    corner: [f32; 3],
    goal: f32,
    amount: f32,
}
impl Field {
    pub(super) fn place(&mut self, ground: Ground, pressure: f32, rate: f32) {
        self.goal = if ground == Ground::Pedal {
            0.206 + 0.30 * pressure
        } else {
            0.
        };
        if self.corner[0] == 0. && self.goal > 0. {
            self.corner = [111., 427., 2240.].map(|hz| (std::f32::consts::PI * hz / rate).tan());
        }
    }
    #[inline]
    pub(super) fn colour(&mut self, y: &mut [f32; 2], smoothing: f32) {
        self.amount += smoothing * (self.goal - self.amount);
        if self.goal == 0. && self.amount < 0.0001 {
            if self.amount != 0. {
                *self = Self::default();
            }
            return;
        }
        let mid = 0.5 * (y[0] + y[1]);
        let clear = mid - self.band[0].low(mid, self.corner[0], 1.35);
        let tilt = clear - 2. * 1.24 * self.band[1].split(clear, self.corner[1], 1.24).1;
        let side = self.band[2].low(tilt, self.corner[2], 1.38) * self.amount;
        y[0] += side;
        y[1] -= side;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::pole;

    #[test]
    fn changing_the_string_image_preserves_mono_and_releases_before_the_next_piece() {
        let rate = 48000.;
        let speed = pole(1.28, rate);
        let mut field = Field::default();
        field.place(Ground::Pedal, 0.94, rate);
        let mut affected = 0;
        for i in 0..24000 {
            let x = 0.19 * (i as f32 * 0.061).sin();
            let mut frame = [x, x];
            field.colour(&mut frame, speed);
            assert!((frame[0] + frame[1] - 2. * x).abs() < 1e-6);
            assert!(frame.iter().all(|x| x.is_finite() && x.abs() < 0.7));
            if (frame[0] - frame[1]).abs() > 0.01 {
                affected += 1;
            }
        }
        assert!(affected > 16000);
        field.place(Ground::Changes, 0.4, rate);
        for _ in 0..96000 {
            field.colour(&mut [0.; 2], speed);
        }
        let mut flat = [0.1, -0.14];
        field.colour(&mut flat, speed);
        assert_eq!(flat, [0.1, -0.14]);
    }
}
