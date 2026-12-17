//! Pulse performance rack. A sample is just the excitation of one voice.
//! Filter articulation and release belong to the note, not to the recording.
pub(crate) mod kit;
mod register;
use crate::{
    instruments::{
        Strike,
        club::{Bass, ClubStep, Detail, Hits, Keyboard, Low, Patch},
    },
    oscillator::Model,
    sampler::{self, Envelope, Event, Pool, Zone, nearest},
    synth::{Frame, Random, Wave, decay, pole},
};
#[derive(Default)]
pub struct Circuit {
    #[cfg(test)]
    pub events: Option<Vec<(Event, sampler::Pickup, u8, bool)>>,
    started: bool,
    low: Pool<6>,
    keys: Pool<40>,
    riff: Pool<12>,
    kicks: Pool<4>,
    hats: Pool<4>,
    percs: Pool<16>,
    goal: f32,
    cutoff: f32,
    field: register::Field,
    smooth: f32,
    pub pump: f32,
    pub kick_envelope: f32,
    duck_attack: f32,
    attack: f32,
    snap: f32,
    soft: f32,
    shell: crate::dsp::Filter,
    shell_hz: f32,
    shell_level: f32,
    tip: Frame,
    bronze: Frame,
    hat_edge: [crate::dsp::Filter; 2],
    hat_corner: f32,
    edge_mix: f32,
    edge_goal: f32,
    rounding: f32,
    release: f32,
}
fn rate(pitch: f32, zone: Zone) -> f32 {
    2f32.powf((pitch - zone.center) / 12.)
}

// The only performance state that determines which one-shots to launch.
// The inspector can advance this along with the score without copying DSP.
#[derive(Default, Clone, Copy)]
pub struct Hands {
    ground: crate::development::Ground,
    keys_ground: crate::development::Ground,
    figure_ground: crate::development::Ground,
    skin: Option<f32>,
    upstroke: bool,
    shading: f32,
    offset: [f32; 7],
    kit: [(u8, crate::development::Ground); 2],
    blend: f32,
    kick: u8,
    tuning: i32,
    companion: u8,
    depth: f32,
    tone: u8,
    soften: f32,
    bass_damping: f32,
}

pub struct Rack<'a> {
    pub cast: crate::timbre::Cast,
    pub live: Option<(&'a mut Circuit, f32)>,
    pub slot: &'a mut crate::trace::Slot,
}
impl Rack<'_> {
    fn sound(&mut self, row: u8, pitch: i32, event: Event) {
        self.emit(row, pitch, event, true);
    }
    // Only a supporting layer of a note that already has a contact
    // may develop slowly. Its envelope never defines a second beat.
    fn bloom(&mut self, row: u8, pitch: i32, event: Event) {
        self.emit(row, pitch, event, false);
    }
    fn emit(&mut self, row: u8, pitch: i32, mut event: Event, direct: bool) {
        // One stamp per player, shared by every layer of its strike.
        // Preserve the score gate, root and the actual attack time.
        let body = self.cast.voice(row).physical();
        let env = &mut event.env;
        let amount = match row {
            0 => 0.31,
            1..=3 => 0.55,
            4 => 0.61,
            _ => 1.,
        };
        env.attack *= 1. + 0.70 * body.rise * amount;
        env.release *= 1. + 0.30 * body.ring * amount;
        env.close *= 1. + 0.58 * body.ring * amount;
        env.drive *= 1. + 0.49 * body.edge * amount;
        env.resonance = (env.resonance * (1. + 0.21 * body.point * amount)).clamp(0.43, 2.);
        env.low *= 1. + 0.44 * amount * body.brightness;
        env.high *= 1. + 0.68 * amount * body.brightness;
        if row > 0 && row < 4 {
            // Shorten the brighter top sounds. The kick keeps its tuning.
            event.ratio *= 1. + 0.089 * body.point;
            event.env.gate *= (1. - 0.16 * body.edge).min(1.);
            if row == 1 {
                // A burst of hand contacts can peak well after the first
                // strike. Keep the initial crack above the later cluster.
                event.level *= 1.24;
                event.env.relax = 0.49;
            }
        } else if row >= 5 {
            // A recorded attack already includes the player approaching
            // the string. Keep the longer swell for sustained voices.
            let rise = if event.zone.model == Model::Recording && env.attack < 0.014 {
                0.002
            } else {
                0.012
            };
            env.attack += rise * body.rise.max(0.) * env.gate.min(0.48) / 0.48;
            if env.carrier == Model::Rotor && env.blend > 0. {
                // Transients belong to the captured key. A slow velocity
                // curve otherwise erases the entire first strike.
                env.attack *= 0.31;
            }
            env.band = (env.band + 0.14 * body.point).clamp(-0.12, 0.64);
            env.relax = (env.relax + 0.095 * body.edge).clamp(0., 0.96);
            event.level *= 1. - 0.09 * body.brightness + 0.095 * body.rise;
        }
        if direct && row >= 4 {
            // Bound the attack after touch, timbre and articulation.
            // Approach the limit continuously so a softer hand still
            // sounds different from a hard strike on the same note.
            let limit = match (event.zone.model, row) {
                (Model::Recording, _) => 0.002,
                (Model::Plectrum | Model::Bridge | Model::Fingerboard, _) => 0.003,
                (_, 4) => 0.005,
                _ => 0.007,
            };
            let rise = event.env.attack;
            event.env.attack = rise / (1. + (rise / limit).powi(2)).sqrt();
        }
        let pickup = sampler::Pickup::at(event, body);
        #[cfg(test)]
        if let Some((c, _)) = &mut self.live
            && let Some(events) = &mut c.events
        {
            events.push((event, pickup, row, direct));
        }
        if let Some((c, sr)) = &mut self.live {
            c.started = true;
            let played = match row {
                0 => c.kicks.hit(event, *sr, pickup),
                1 | 3 => c.percs.hit(event, *sr, pickup),
                2 => c.hats.hit(event, *sr, pickup),
                4 => c.low.hit(event, *sr, pickup),
                5 | 7 => c.keys.hit(event, *sr, pickup),
                6 => c.riff.hit(event, *sr, pickup),
                _ => unreachable!(),
            };
            if !played {
                self.slot.h.rejected += 1.;
                return;
            }
        }
        self.slot.source(row, pitch, event, pickup);
    }
}
impl Hands {
    pub fn step(&mut self, mut score: ClubStep, rack: &mut Rack) {
        self.offset = score.timing.delay;
        self.shading = score.light - 0.5;
        let first = score.kit.is_some();
        if let Some(set) = score.kit {
            self.ground = set.ground;
            self.keys_ground = set.keys_ground;
            self.figure_ground = set.figure_ground;
            self.skin = set.skin;
            self.kit = set.top;
            self.blend = set.blend;
            self.companion = set.companion;
            self.kick = set.kick;
            self.tuning = set.tuning;
            self.depth = set.depth;
            self.tone = set.tone;
            self.soften = set.soften;
            self.bass_damping = set.bass_damping;
        }
        if let Some((c, sr)) = &mut rack.live {
            c.started = true;
            c.goal = score.sweep.clamp(0.05, 1.);
            let [from, to] = self.kit.map(|(_, ground)| match ground {
                crate::development::Ground::Changes => 1.,
                crate::development::Ground::Pedal => 0.26 + 0.38 * self.depth,
                _ => 0.,
            });
            c.edge_goal = from + self.blend * (to - from);
            if first {
                c.field.place(self.keys_ground, self.depth, *sr);
            }
            if c.smooth == 0. {
                c.smooth = pole(1.28, *sr);
                c.rounding = pole(11800., *sr);
                c.hat_corner = (std::f32::consts::PI * 8100_f32.min(0.33 * *sr) / *sr).tan();
                c.cutoff = c.goal;
            }
        }
        // No sample is advanced between these two boundaries. Let the old
        // layers see the *real* first frame of each arriving note, after
        // spreading the strings of a chord and selecting the registrations.
        let prior = rack
            .live
            .as_ref()
            .map(|(c, _)| (c.keys.len(), c.riff.len()));
        self.hit(score.beats, Random::new(score.drum_seed), rack);
        if let Some(bass) = score.bass {
            self.bass(bass, rack);
        }
        for note in score.comping.into_iter().flatten() {
            self.chord_key(
                note,
                self.offset[if score.keys.is_some() { 5 } else { 6 }],
                rack,
            );
        }
        for note in score.bow.into_iter().flatten() {
            self.stroke(note, rack);
        }
        if let Some(group) = score.figure {
            for n in group.notes.into_iter().flatten() {
                self.key(
                    n,
                    &group,
                    true,
                    &mut Random::new(score.drum_seed ^ n.pitch as u32),
                    rack,
                );
            }
        }
        if let Some(group) = score.keys {
            for n in group.notes.into_iter().flatten() {
                self.key(n, &group, false, &mut score.colour, rack);
            }
        }
        if let (Some((keys, riff)), Some((c, rate))) = (prior, &mut rack.live)
            && (c.keys.len() > keys || c.riff.len() > riff)
        {
            // The answer may retire itself. Only the foreground may
            // interrupt both hands.
            let lead = if c.keys.len() > keys {
                c.keys.handoff(keys, std::iter::empty(), *rate)
            } else {
                0
            };
            let other = c.riff.handoff(riff, c.keys.arrivals(keys, *rate), *rate);
            rack.slot.h.damped += (lead + other) as f32;
        }
    }
    fn bass(&mut self, bass: Bass, rack: &mut Rack) {
        use Low::*;
        let Bass { note: n, sound, .. } = bass;
        if let Some((c, sr)) = &mut rack.live {
            let attack = if matches!(sound, Finger | Picked | Upright) {
                0.00017
            } else {
                0.0005
            };
            c.low.choke_after(self.offset[4] + attack, 0.0052, *sr);
        }
        if matches!(
            self.ground,
            crate::development::Ground::Figure | crate::development::Ground::Pedal
        ) {
            self.foundation(n, sound, rack);
            return;
        }
        self.upstroke = !self.upstroke;
        let strong = n.velocity > 0.84;
        let attack = if !strong {
            sampler::SOFT
        } else if self.upstroke {
            sampler::FINGER
        } else {
            sampler::FINGER_B
        };
        let moves = self.ground == crate::development::Ground::Changes;
        if moves && sound == Sub {
            // A soft finger contact gives a sustained electric low end a
            // readable beginning on a small speaker. One pitch, one gate.
            let zone = nearest(attack, n.pitch, strong);
            rack.sound(
                4,
                n.pitch,
                Event {
                    zone,
                    ratio: rate(n.pitch as f32, zone),
                    pitch: n.pitch,
                    level: n.level * if strong { 0.66 } else { 0.48 },
                    delay: self.offset[4] + 0.0005,
                    env: Envelope {
                        low: 278.,
                        high: 980. * n.velocity,
                        relax: 0.52,
                        close: 0.082,
                        drive: 0.38,
                        ..Envelope::drum(0., 0.006, n.seconds, 0.042)
                    },
                    ..Default::default()
                },
            );
        }
        // The upper octave carries the line on the string itself. Do
        // not add a second loud fundamental under the whole octave.
        let neck = ((n.pitch as f32 - 34.) / 12.).clamp(0., 1.);
        let damp = self.bass_damping;
        if matches!(sound, Upright | Sub | Square | Picked) {
            let (zone, scale, onset, release, base, sweep, close, q, drive) = match sound {
                Upright => (
                    nearest(sampler::UPRIGHT, n.pitch, false),
                    1.47 - 0.17 * damp,
                    0.0015 + 0.007 * damp,
                    0.085,
                    630.,
                    1640.,
                    0.17,
                    1.33,
                    0.27,
                ),
                Picked => (
                    nearest(attack, n.pitch, strong),
                    // The recorded pick lends definition to the low
                    // string but should not hit like a separate drum.
                    (if moves { 0.84 } else { 0.73 - 0.15 * neck }) * (1. - 0.35 * damp),
                    0.0078
                        + 0.005 * neck
                        + 0.017 * damp
                        + 0.009 * (1. - n.velocity).max(0.).powi(2),
                    0.034 + 0.038 * n.seconds.min(0.65),
                    140. + 92. * n.velocity,
                    (416. + 217. * n.velocity) * (if moves { 1.65 } else { 1. - 0.22 * neck }),
                    0.039 + 0.079 * n.seconds.min(0.6),
                    1.37,
                    0.36 + 0.19 * n.velocity,
                ),
                Sub => (
                    Zone::live(Model::Sub),
                    1.38,
                    0.010,
                    0.125,
                    165.,
                    233.,
                    0.093,
                    1.11,
                    0.42,
                ),
                Square => (
                    Zone::live(Model::Square),
                    1.18,
                    0.0031,
                    0.063,
                    123.,
                    625.,
                    0.047,
                    1.11,
                    0.76,
                ),
                _ => unreachable!(),
            };
            // Preserve the pluck, then let a low oscillation take over where
            // the recorded body decays. Leave the acoustic attack in front.
            if matches!(sound, Upright | Picked) {
                let muted = sound == Upright;
                rack.bloom(
                    4,
                    n.pitch,
                    Event {
                        zone: zone.reinforcement(rate(n.pitch as f32, zone)),
                        ratio: 2f32.powf((n.pitch as f32 - 69.) / 12.),
                        level: n.level
                            * (if muted && !moves {
                                1.56 - 0.45 * neck
                            } else if muted {
                                0.86
                            } else if moves {
                                1.51 - 0.33 * neck
                            } else {
                                1.56 - 0.90 * neck
                            }),
                        delay: self.offset[4] + 0.00017,
                        pitch: n.pitch,
                        pan: 0.,
                        env: Envelope {
                            attack: if muted { 0.032 } else { 0.020 },
                            low: 143.,
                            high: 90.,
                            close: 0.11,
                            drive: 0.45,
                            ..Envelope::drum(
                                0.,
                                0.,
                                n.seconds,
                                if muted && !moves { 0.126 } else { 0.061 },
                            )
                        },
                    },
                );
            }
            rack.sound(
                4,
                n.pitch,
                Event {
                    zone,
                    ratio: rate(n.pitch as f32, zone),
                    level: n.level * scale,
                    pan: 0.,
                    delay: self.offset[4]
                        + if matches!(sound, Sub | Square) {
                            0.0005
                        } else {
                            0.00017
                        },
                    pitch: n.pitch,
                    env: Envelope {
                        relax: if sound == Picked { 0.37 } else { 0. },
                        bend: 0.,
                        carrier: Model::Square,
                        blend: if sound == Upright { 0.28 } else { 0. },
                        attack: onset,
                        gate: n.seconds,
                        release,
                        low: base,
                        high: sweep * n.velocity * (0.56 + n.colour) * (1. - 0.58 * damp),
                        close,
                        resonance: q,
                        band: 0.,
                        drive,
                    },
                },
            );
            return;
        }
        let (manual, body, finger, low, sweep, close, release, resonance, drive) = match sound {
            Muted => (
                sampler::REED,
                2.13,
                0.,
                165.,
                632.,
                0.058,
                0.064,
                1.08,
                0.88,
            ),
            Hollow => (
                sampler::DRAWBAR,
                2.07,
                0.,
                137.,
                465.,
                0.073,
                0.085,
                1.16,
                1.12,
            ),
            Reed => (
                sampler::FULL,
                1.27,
                0.,
                154.,
                918.,
                0.068,
                0.053,
                0.79,
                1.21,
            ),
            Finger => (
                sampler::DRAWBAR,
                1.16,
                0.62,
                111.,
                241.,
                0.054,
                0.039,
                1.12,
                0.55,
            ),
            Upright | Sub | Square | Picked => unreachable!(),
        };
        if matches!(sound, Reed) {
            // The full set of drawbars has a strong second harmonic.
            // A quiet fundamental from the same manual anchors the chord.
            let zone = nearest(sampler::DRAWBAR, n.pitch, false);
            rack.sound(
                4,
                n.pitch,
                Event {
                    zone,
                    ratio: rate(n.pitch as f32, zone),
                    level: 1.61 * n.level,
                    pan: 0.,
                    delay: self.offset[4] + 0.001,
                    pitch: n.pitch,
                    env: Envelope {
                        relax: 0.,
                        bend: 0.,
                        carrier: Model::Recording,
                        blend: 0.,
                        attack: 0.0041,
                        gate: n.seconds,
                        release: 0.062,
                        low: 89.,
                        high: 120.,
                        close: 0.022,
                        band: 0.,
                        resonance: 1.09,
                        drive: 0.64,
                    },
                },
            );
        }
        if finger > 0. {
            let zone = nearest(attack, n.pitch, strong);
            rack.sound(
                4,
                n.pitch,
                Event {
                    zone,
                    ratio: rate(n.pitch as f32, zone),
                    level: finger * n.level * (1. - 0.37 * damp),
                    pan: 0.,
                    delay: self.offset[4] + 0.00017,
                    pitch: n.pitch,
                    env: Envelope {
                        relax: 0.,
                        bend: 0.,
                        carrier: Model::Recording,
                        blend: 0.,
                        attack: 0.00083,
                        gate: n.seconds,
                        release: 0.035,
                        low: 200. + 143. * n.colour,
                        high: 390. + 1790. * n.velocity * n.colour,
                        close: 0.096,
                        band: 0.,
                        resonance: 1.13,
                        drive: 0.79,
                    },
                },
            );
        }
        let zone = nearest(manual, n.pitch, false);
        if moves && finger > 0. && n.seconds > 0.36 {
            // Let the finger and drawbars decay naturally. A soft manual
            // rank carries the rest of the written note, including a slow
            // pulse during a change of mode. No looping the attack.
            let contact = (n.seconds - 0.36).min(0.24) / 0.24;
            rack.sound(
                4,
                n.pitch,
                Event {
                    zone: Zone::live(Model::Sub),
                    pitch: n.pitch,
                    ratio: 2f32.powf((n.pitch - 69) as f32 / 12.),
                    level: n.level * (0.31 + 0.56 * contact),
                    delay: self.offset[4] + 0.0005,
                    env: Envelope {
                        low: 228.,
                        high: 70.,
                        drive: 0.30,
                        ..Envelope::drum(0., 0.18, n.seconds, 0.060)
                    },
                    ..Default::default()
                },
            );
        }
        let mix = match sound {
            Muted => 0.42,
            Hollow => 0.36,
            Finger => 0.17,
            _ => 0.,
        };
        let stroke = if sound == Muted && !moves {
            (n.velocity * n.velocity).min(1.)
        } else {
            1.
        };
        rack.sound(
            4,
            n.pitch,
            Event {
                zone,
                ratio: rate(n.pitch as f32, zone),
                level: body
                    * n.level
                    * (1. + 0.41 * mix)
                    * if sound == Muted {
                        1.20 + 0.48 * neck
                    } else {
                        1.
                    },
                pan: 0.,
                delay: self.offset[4] + 0.0005,
                pitch: n.pitch,
                env: Envelope {
                    relax: if matches!(sound, Muted | Hollow) {
                        0.32
                    } else {
                        0.13
                    },
                    bend: 0.,
                    carrier: Model::Square,
                    blend: mix,
                    attack: if finger > 0. {
                        0.0059
                    } else {
                        0.0031 + 0.014 * (1. - stroke)
                    },
                    gate: n.seconds,
                    release: release + 0.066 * (1. - stroke),
                    low: low + 119. * mix + 70. * mix * neck,
                    high: sweep
                        * n.velocity
                        * (0.45 + 0.8 * n.colour + 0.68 * mix)
                        * (1. - 0.5 * damp),
                    close: close + 0.087 * (1. - stroke),
                    resonance,
                    band: 0.,
                    drive,
                },
            },
        )
    }
    fn key(&mut self, n: Strike, group: &Keyboard, figure: bool, r: &mut Random, rack: &mut Rack) {
        let patch = group.patch;
        let from = if figure || n.pitch == group.top().pitch {
            group.from
        } else {
            0
        };
        if self.register(n, patch, figure, from, rack) {
            return;
        }
        let body = rack.cast.voice(if figure { 6 } else { 5 }).physical();
        let hard = n.velocity + 0.055 * r.signed() + 0.15 * body.edge > 0.86;
        let (set, amp, attack, tail, f0, delta, shut): (&[Zone], f32, f32, f32, f32, f32, f32) =
            match patch {
                Patch::Pearl
                | Patch::FeltPulse
                | Patch::Tenor
                | Patch::Harmon
                | Patch::Breath
                | Patch::RoundHorn
                | Patch::Brass
                | Patch::Choir => unreachable!(),
                Patch::Acid => (&[], 1.15, 0.0011, 0.042, 257., 2850., 0.075),
                Patch::Cloud => (&[], 1.41, 0.024, 0.196, 585., 4730., 0.16),
                Patch::Guitar => (sampler::GUITAR, 1.39, 0.0018, 0.117, 1240., 3520., 0.147),
                Patch::Mallet => (sampler::MALLETS, 1.60, 0.0007, 0.081, 1450., 4230., 0.064),
                Patch::Harp => (sampler::HARP, 1.45, 0.0027, 0.18, 724., 3480., 0.162),
                Patch::Clean => (sampler::CLEAN, 1.16, 0.0016, 0.157, 1294., 3970., 0.193),
                Patch::Grand => (sampler::GRAND, 1.71, 0.00043, 0.139, 2340., 5170., 0.196),
                Patch::Felt => (sampler::FELT, 1.75, 0.0001, 0.158, 1870., 5240., 0.37),
                Patch::Clavi => (sampler::CLAVI, 1.24, 0.00083, 0.046, 620., 3540., 0.079),
                Patch::Drawbars => (sampler::ORGAN, 1.09, 0.0021, 0.136, 247., 4440., 0.067),
                Patch::Wurlitzer => (sampler::WURLI, 1.12, 0.00056, 0.095, 1250., 5660., 0.21),
                Patch::FmPiano => (sampler::FM, 1.18, 0.0037, 0.122, 820., 3100., 0.131),
                Patch::Pulse => (sampler::CLARION, 1.53, 0.0031, 0.116, 625., 3470., 0.124),
                Patch::Round => (sampler::FM, 1.53, 0.00094, 0.073, 290., 3830., 0.038),
                Patch::Stab => (sampler::BRASS, 1.38, 0.00068, 0.048, 240., 6470., 0.025),
                Patch::Strings => (sampler::ENSEMBLE, 0.95, 0.0028, 0.103, 368., 4920., 0.068),
            };
        let zone = match patch {
            Patch::Acid => Zone::live(match body.family {
                1 => Model::Wire,
                3 => Model::Reed,
                4 => Model::Ensemble,
                5 => Model::Rotor,
                _ => Model::Resonant,
            }),
            Patch::Cloud => Zone::live(match body.family {
                1 | 3 => Model::Reed,
                2 => Model::Rotor,
                5 => Model::Wire,
                _ => Model::Ensemble,
            }),
            _ => sampler::sounding(set, n.pitch, hard, n.seconds, 0.),
        };
        let tone = if figure { self.companion } else { self.tone };
        // A change of touch moves the partials and the transient of
        // the *same* key. Keep the opposite hand gentler at the crest.
        let colour = self.shading * if figure { -0.43 } else { 1. };
        let shade = [0.66, 1., 1.44][tone as usize % 3] * (1. + 0.67 * colour);
        let drive = [0.34, 1.1, 1.86][tone as usize / 3] * (1. + 0.47 * colour);
        let pitch = n.pitch as f32 + 0.016 * r.signed();
        // A note held across the pulse must still speak after the
        // downbeat. Short notes close before they crowd the next reply.
        use crate::rhythm::Art;
        let sustain = match n.mark.art {
            Art::Sync => 0.35,
            Art::Landing | Art::Line if n.mark.units >= 6 => 0.19,
            _ => 0.,
        };
        let clipped = n.mark.art == Art::Short;
        let mut entry = Event {
            zone,
            ratio: rate(pitch, zone),
            level: n.level * amp,
            pan: n.pan,
            delay: self.offset[if figure { 6 } else { 5 }]
                + group.spread(n.pitch)
                + 0.0012 * r.unit(),
            pitch: n.pitch,
            env: Envelope {
                relax: 0.,
                bend: 0.,
                carrier: Model::Recording,
                blend: 0.,
                attack: attack * (1. - 0.46 * colour),
                gate: n.seconds,
                release: tail * (0.88 + 0.25 * r.unit()) * if clipped { 0.67 } else { 1. },
                low: f0 * (0.71 + 0.56 * n.colour),
                high: delta * (0.38 + 0.93 * n.colour) * shade,
                close: shut * (1. + 0.46 * colour) + sustain * n.seconds.min(0.42),
                resonance: 1.12 - 0.27 * n.colour,
                band: match patch {
                    Patch::Stab => 0.59,
                    Patch::Strings => 0.23,
                    Patch::Clavi => 0.14,
                    _ => 0.,
                },
                drive,
            },
        };
        match patch {
            Patch::Acid => entry.env.band = 0.13,
            Patch::Cloud => {
                entry.pan = (1.52 * n.pan).clamp(-0.8, 0.8);
                entry.env.resonance = 0.87;
                entry.env.band = 0.13;
                entry.env.drive = 0.87;
            }
            Patch::Felt | Patch::Grand => {
                entry.env.drive *= 0.21;
                entry.env.resonance = 1.27;
                entry.pan *= 1.45;
            }
            Patch::Harp => {
                entry.env.resonance = 0.67;
                entry.env.drive = 0.46;
                entry.pan = (1.26 * n.pan).clamp(-0.83, 0.83);
            }
            Patch::Mallet => {
                // The smaller bars speak more immediately. Let the upper
                // octave bloom a little past the contact with the mallet.
                let height = ((n.pitch - 59) as f32 / 11.).clamp(0., 1.);
                entry.env.attack *= 1. + 2.7 * height;
                entry.env.high *= 1. - 0.54 * height;
                entry.level *= 1. - 0.16 * height;
                entry.env.resonance = 1.18;
                entry.env.drive = 0.86;
                entry.env.band = 0.11;
            }
            Patch::FmPiano => {
                // Press into the tine, then let it relax. Soften the tip
                // at the bright end, preserving the moving upper partials.
                let high = ((pitch - 60.) / 16.).clamp(0., 1.);
                entry.env.attack += 0.008 * high;
                entry.env.drive *= 0.32;
                entry.env.high *= 1. - 0.38 * high;
                entry.level *= 1. - 0.19 * high;
            }
            Patch::Guitar | Patch::Clean => {
                // A pick takes a few milliseconds to cross a voicing.
                entry.env.drive *= 0.37;
                entry.env.attack *= if figure { 3.7 } else { 2.25 };
                entry.env.high *= 0.79;
                entry.level *= if figure { 0.73 } else { 0.89 };
                entry.env.resonance = 1.19;
                // The upper strings have a narrow peak around the pick.
                // Reduce the initial edge without shortening the note.
                let lift = ((pitch - 57.) / 14.).clamp(0., 1.);
                entry.level *= 1. - 0.26 * lift;
                entry.env.high *= 1. - 0.44 * lift;
                entry.env.attack += 0.006 * lift;
                entry.env.low *= 0.86;
            }
            _ => {}
        }
        // The key can remain down across the beat. Its transient
        // hands the space back to the drums within that same beat.
        let length = n.seconds.min(0.93);
        let hz = 440. * 2f32.powf((pitch - 69.) / 12.);
        let voice = &mut entry.env;
        match patch {
            Patch::Pulse => {
                voice.drive = 0.36 + 0.31 * drive;
                voice.band = 0.12;
                // Keep the low stop audible after the tine has faded.
                // Above middle C a strong third partial reads as a whistle.
                let low = ((61. - pitch) / 13.).clamp(0., 1.);
                entry.level *= 1.07 + 0.36 * low;
                voice.low = hz * (1.85 + 0.55 * low);
                voice.high = 632. + 1970. * n.colour * shade;
                voice.close = 0.042 + 0.069 * n.colour + 0.021 * length;
                voice.relax = 0.57 - 0.14 * low;
                voice.attack = 0.007 + 0.009 * length;
            }
            Patch::Round => {
                voice.carrier = Model::Rotor;
                voice.blend = (0.81 + 0.10 * body.point - 0.19 * self.shading).clamp(0.68, 1.);
                voice.low = hz * 1.03;
                voice.resonance = 1.28 - 0.40 * n.colour;
                voice.drive = 0.31 + 0.31 * drive;
                voice.close = 0.04 + 0.047 * n.colour + 0.016 * body.ring;
                voice.band = 0.15;
                voice.relax = 0.75;
                voice.attack += 0.006;
                voice.close += 0.076 * length;
            }
            Patch::Acid => {
                let pressure = (n.colour * 0.78 + 0.22 * n.velocity).clamp(0., 1.);
                voice.relax = 0.81;
                voice.close = 0.044 + 0.106 * pressure * pressure + 0.059 * length;
                voice.low = 91. + 0.68 * hz;
                voice.attack += 0.002;
                voice.high *= 0.31 + 0.33 * pressure;
                voice.resonance = 0.97 - 0.26 * n.colour;
                voice.drive = 0.66 + 0.46 * drive;
            }
            Patch::Stab | Patch::Drawbars => {
                let held = patch == Patch::Drawbars;
                voice.relax = if held { 0.57 } else { 0.72 };
                voice.close = 0.066 + 0.118 * n.colour + 0.095 * length;
                voice.attack += 0.007 + 0.006 * length;
            }
            Patch::Cloud | Patch::Strings => {
                if patch == Patch::Cloud {
                    voice.relax = 0.46;
                    voice.attack += 0.003 + 0.008 * length;
                    voice.close = 0.097 + 0.24 * n.colour;
                    voice.release += 0.068 * length;
                    voice.high *= 0.8;
                } else {
                    voice.relax = 0.37;
                    voice.attack += 0.014 + 0.030 * length;
                    voice.close += 0.12 * length;
                    voice.high *= 0.69;
                }
                voice.low *= 0.75;
            }
            Patch::Mallet | Patch::Clavi | Patch::Harp => {
                voice.relax = 0.56;
                voice.high *= 0.71;
                voice.attack += 0.002;
            }
            _ => {
                voice.relax = 0.39;
                voice.high *= 0.72;
                voice.attack += 0.002 + 0.003 * length;
            }
        }
        if !clipped {
            voice.release = voice.release.max(0.049 + 0.040 * length);
        }
        if from != 0 {
            // A picked note is connected by touch. Only the electronic
            // keyboards slide, with no playback-rate change on a recording.
            if zone.model != Model::Recording {
                entry.env.bend = (from - n.pitch) as f32;
                entry.env.attack = 0.009;
                entry.env.relax *= 0.94;
            } else {
                entry.env.attack += 0.011;
            }
            entry.level *= 0.93;
            entry.env.high *= 0.73;
            rack.slot.h.legato_from = from as f32;
        }
        // Lean into the body of a soft chord. Damping the top alone
        // leaves the recorded hammer as a conspicuous second beat.
        let touch = (1. - n.velocity).clamp(0., 0.65);
        if matches!(
            patch,
            Patch::Grand
                | Patch::Felt
                | Patch::Wurlitzer
                | Patch::FmPiano
                | Patch::Clavi
                | Patch::Mallet
                | Patch::Harp
        ) {
            entry.env.attack += 0.003 + 0.024 * touch;
            entry.env.high *= 1. - 0.47 * touch;
            entry.env.drive *= 1. - 0.25 * touch;
        }
        // The sample supplies the identity and timing of the strike.
        // Share the paired ranks across both hands without extra voices.
        if zone.model == Model::Recording && patch != Patch::Round {
            let amount = match patch {
                Patch::Pulse => 0.81,
                Patch::Stab => 0.76,
                Patch::Drawbars => 0.65,
                Patch::FmPiano => 0.57,
                Patch::Felt | Patch::Grand => 0.49,
                Patch::Strings => 0.48,
                // The clavinet's pickup changes the balance between
                // pluck and ringing string. Saturation alone barely
                // distinguishes the quiet registrations after filtering.
                Patch::Clavi => [0.31, 0.47, 0.63][tone as usize / 3],
                Patch::Guitar | Patch::Clean => 0.47,
                Patch::Mallet | Patch::Harp => 0.39,
                _ => 0.30,
            };
            entry.env.carrier = Model::Pair;
            entry.env.blend = (amount + 0.085 * body.ring - 0.03 * colour).clamp(0.24, 0.92);
            entry.env.low = entry.env.low.min(288. + 1.46 * hz);
            entry.env.high = entry.env.high.min(2200. + 1370. * n.colour);
            entry.env.relax *= 0.74;
            entry.env.release += 0.034 * length;
            entry.level *= match patch {
                Patch::Pulse => 0.78,
                Patch::Stab | Patch::Drawbars => 0.96,
                Patch::Felt | Patch::Grand | Patch::FmPiano => 1.18,
                _ => 1.05,
            };
        }
        let ground = if figure {
            self.figure_ground
        } else {
            self.keys_ground
        };
        if ground == crate::development::Ground::Cell
            && matches!(
                patch,
                Patch::Felt
                    | Patch::Grand
                    | Patch::Wurlitzer
                    | Patch::FmPiano
                    | Patch::Guitar
                    | Patch::Clean
                    | Patch::Harp
                    | Patch::Mallet
            )
        {
            // Preserve the changing partials of the struck string or tine.
            // Keep the paired oscillator well below the recorded contact.
            entry.env.blend *= 0.14;
            entry.env.attack *= 0.24;
            entry.env.low *= 1.42;
            entry.env.high *= 1.56;
            entry.env.release *= 1.24;
        }
        if self.keys_ground == crate::development::Ground::Changes && !figure {
            // Do not replace the soft hammer and the pickup by a second
            // lead. Let the sampled instrument keep its real transient.
            entry.env.blend *= 0.27;
            entry.env.attack *= 0.54;
            entry.env.high *= 1.26;
            entry.env.release *= 1.15;
            entry.env.relax *= 0.92;
        }
        if figure {
            // Ease the second hand in under the ringing first one.
            entry.env.attack += 0.013 + 0.013 * length;
            entry.env.high *= 0.62;
            entry.env.band *= 0.47;
            entry.env.drive *= 0.66;
            entry.env.relax *= 0.83;
            entry.env.release = entry.env.release.clamp(0.067, 0.115);
        } else if matches!(
            patch,
            Patch::Stab | Patch::Drawbars | Patch::Pulse | Patch::Strings
        ) {
            // Trade the narrow reed/brass peak for body on a held chord.
            entry.env.band *= 0.45;
            entry.env.drive *= 0.71;
            entry.env.resonance = entry.env.resonance.max(1.08);
            entry.env.release += 0.044 * length;
        }
        if !figure && self.soften > 0. {
            let approach = self.soften;
            let sustained = matches!(
                patch,
                Patch::Cloud | Patch::Strings | Patch::Stab | Patch::Drawbars | Patch::Acid
            );
            entry.level *= 1. - approach * if sustained { 0.44 } else { 0.18 };
            entry.env.low *= 1. - 0.29 * approach;
            entry.env.high *= 1. - 0.84 * approach;
            entry.env.drive *= 1. - 0.32 * approach;
            entry.env.attack +=
                approach * (if sustained { 0.093 } else { 0.012 }) * n.seconds.min(0.6) / 0.6;
        }
        // A second register is part of the instrument. It has its own
        // articulation; no artificial chorus from a pitch-shifted copy.
        let stop = match patch {
            Patch::Pulse => Some((sampler::FM, 0., 0.34, 0.123)),
            // The low drawbar belongs to the main organ. On the inside
            // part keep the reed on the same key, clear of the bass.
            Patch::Drawbars if figure => Some((sampler::REED, 0., 0.32, 0.095)),
            Patch::Drawbars => Some((sampler::REED, -12., 0.50, 0.18)),
            Patch::Stab => Some((sampler::CLAVI, 0., 0.67, 0.077)),
            Patch::Strings => Some((sampler::FM, 0., 0.63, 0.18)),
            _ => None,
        };
        if let Some((register, offset, weight, fall)) = stop {
            entry.env.resonance = if patch == Patch::Pulse {
                1.27 - 0.14 * n.colour
            } else {
                1.11 - 0.18 * n.colour
            };
            entry.env.drive *= 0.74;
            let under = nearest(register, n.pitch + offset as i32, false);
            // The FM tine and the reed radiate from opposite ends of
            // the same cabinet. Keep the cabinet still through the line.
            let spread = if patch == Patch::Pulse && !figure {
                0.21 + 0.12 * self.shading
            } else {
                0.
            };
            entry.pan -= spread;
            rack.bloom(
                if figure { 6 } else { 5 },
                n.pitch,
                Event {
                    zone: under,
                    pitch: n.pitch + offset as i32,
                    ratio: rate(pitch + offset - 0.024, under),
                    level: entry.level * weight * (1. + 0.45 * colour) * (1. + 0.52 * body.point),
                    pan: if patch == Patch::Pulse {
                        0.86 * n.pan + 1.29 * spread
                    } else {
                        -0.42 * n.pan
                    },
                    delay: self.offset[if figure { 6 } else { 5 }] + 0.004 + 0.002 * r.unit(),
                    env: Envelope {
                        carrier: Model::Recording,
                        blend: 0.,
                        low: if patch == Patch::Pulse { 755. } else { 571. },
                        high: if patch == Patch::Pulse { 4470. } else { 2170. },
                        drive: 0.80,
                        close: if patch == Patch::Pulse { 0.061 } else { 0.099 } + sustain * 0.11,
                        attack: if patch == Patch::Pulse {
                            if from != 0 { 0.018 } else { 0.0033 }
                        } else {
                            entry.env.attack.max(if from != 0 { 0.018 } else { 0.0039 })
                        },
                        relax: if patch == Patch::Pulse { 0.91 } else { 0.52 },
                        release: if clipped { f32::min(fall, 0.046) } else { fall },
                        ..entry.env
                    },
                },
            );
        }
        rack.sound(if figure { 6 } else { 5 }, n.pitch, entry)
    }
    fn hit(&mut self, hits: Hits, mut r: Random, rack: &mut Rack) {
        let family = self.kit[usize::from(self.blend >= 0.5)].0 as usize;
        let kind = kit::colour(family as u8);
        let variant = (r.next() & 1) as usize;
        let detune = 0.018 * r.signed();
        if let Some(gain) = hits.kick {
            let room = self.kick / 4;
            let kind = kit::colour(self.kick);
            let drum = kit::kick(self.kick);
            let hz = 440. * 2f32.powf((self.tuning as f32 - 69.) / 12.);
            let scale = [0.84, 0.73, 0.93, 0.94][room as usize];
            let top = kit::contact(self.kick, variant);
            let rim = top.index == sampler::RIM[0].index;
            let broken = self.ground == crate::development::Ground::Pedal;
            let gain = gain * if broken { 0.88 } else { scale };
            let felt = if self.ground == crate::development::Ground::Figure {
                0.14
            } else {
                1.
            };
            if let Some((c, sr)) = &mut rack.live {
                c.kicks.choke_after(self.offset[0], 0.007, *sr);
                c.shell_hz = (std::f32::consts::PI * hz / *sr).tan();
                c.shell_level = if broken { 0.032 } else { drum.shell };
            }
            if broken {
                rack.sound(
                    0,
                    0,
                    Event {
                        zone: Zone::live(Model::Membrane),
                        ratio: hz / 440.,
                        level: gain * 1.61,
                        delay: self.offset[0],
                        env: Envelope {
                            attack: 0.0025,
                            gate: 0.116,
                            release: 0.057,
                            low: 120.,
                            high: 940.,
                            close: 0.018,
                            resonance: 1.24,
                            drive: 0.33,
                            bend: 34.6 + 0.43 * room as f32,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                );
            } else {
                rack.sound(
                    0,
                    0,
                    Event {
                        zone: drum.zone,
                        ratio: hz / drum.base,
                        level: gain * drum.gain,
                        pan: 0.,
                        delay: self.offset[0],
                        pitch: 0,
                        env: Envelope {
                            drive: drum.drive,
                            ..Envelope::drum(
                                drum.hz * felt,
                                if self.ground == crate::development::Ground::Changes {
                                    0.0030
                                } else if rim {
                                    0.0018
                                } else {
                                    [0.000047, 0.00089, 0.00016, 0.000045][room as usize]
                                },
                                drum.gate,
                                [0.046, 0.042, 0.061, 0.055][kind % 4],
                            )
                        },
                    },
                );
                // The snap is a few milliseconds from the same kit. It ends
                // before the tonal part of the kick and shares its one gate.
                // The pitched rim already has its own strong transient.
                rack.sound(
                    0,
                    0,
                    Event {
                        zone: top,
                        ratio: [1.71, 1.08, 1.58, 1.34, 1.9, 1.26, 1.5, 1.27][kind],
                        level: gain
                            * felt
                            * if rim {
                                0.56
                            } else if self.ground == crate::development::Ground::Changes {
                                0.51
                            } else {
                                1.
                            }
                            * [1.35, 0.39, 1.55, 1.13][room as usize]
                            * [0.215, 0.121, 0.26, 0.147, 0.25, 0.143, 0.2, 0.249][kind],
                        pan: 0.,
                        delay: self.offset[0] + 0.00005,
                        pitch: 0,
                        env: Envelope {
                            // A skin hit has a lower edge than a rimshot.
                            // Give it time to speak before closing the beater.
                            low: 1640. + 340. * (kind % 4) as f32,
                            high: 4820. + 960. * self.depth,
                            close: 0.0021,
                            band: 0.41,
                            resonance: 0.84,
                            drive: 0.38,
                            ..Envelope::drum(0., 0.00015, 0.0036, 0.0026)
                        },
                    },
                );
            }
            if let Some((c, sr)) = &mut rack.live {
                // The drum may arrive halfway through a bass cycle. Move the
                // sidechain, never the gain of a held note, on this sample.
                c.kick_envelope = (gain * 7.).min(1.).max(c.pump);
                c.duck_attack = pole(74., *sr);
                c.release = decay([0.07, 0.14, 0.082, 0.109][room as usize], *sr);
                c.attack = if rim {
                    0.28
                } else {
                    [0.26, 0.71, 0.24, 0.53, 0.27, 0.73, 0.28, 0.19][kind]
                };
                c.soft = pole(292., *sr);
                c.snap = decay(0.021, *sr);
            }
        }
        if let Some((gain, open)) = hits.hat {
            let sticks = self.ground == crate::development::Ground::Changes;
            let grazing = sticks && hits.aperture > 0.24;
            // Each deck retains the sample and articulation of its own
            // cymbal. The bass swap no longer changes both instruments.
            let [old, new] = self
                .kit
                .map(|(k, ground)| kit::Cymbal::section(ground, k, open, grazing, variant));
            let pan = if sticks {
                -0.09 + 0.084 * r.signed()
            } else if self.ground == crate::development::Ground::Cell {
                -0.12 + 0.075 * r.signed()
            } else if open {
                -0.38 + 0.08 * r.signed()
            } else {
                -0.23 + 0.15 * r.signed()
            };
            let delay = self.offset[2] + 0.00065 * r.unit();
            if let Some((c, sr)) = &mut rack.live {
                c.hats.choke_after(delay, 0.0036, *sr);
            }
            let opening = hits.aperture;
            if sticks && self.blend == 0. && grazing {
                // The light edge of the stroke speaks a little after
                // the tip. It shares the hat's choke and cannot accumulate
                // into a continuous noise layer. No third voice in a mix.
                let take = 2 * variant + usize::from(open);
                rack.sound(
                    2,
                    0,
                    Event {
                        zone: sampler::SHAKER[take],
                        ratio: 0.96 + 0.09 * opening - detune,
                        level: gain * (0.10 + 0.23 * opening),
                        pan: 0.053,
                        delay: delay + if open { 0.003 } else { 0.0015 },
                        pitch: 0,
                        env: Envelope::drum(
                            7800. + 3400. * opening,
                            0.0016,
                            0.025 + 0.047 * opening,
                            0.027,
                        ),
                    },
                );
            }
            let cell = self.ground == crate::development::Ground::Cell;
            let (gate, release) = if cell && !open {
                // Close the foot along with the stick, before a following
                // pickup. Closed metal used to ring as long as a bass note.
                (0.013 + 0.086 * opening, 0.011 + 0.045 * opening)
            } else if cell {
                (0.041 + 0.123 * opening, 0.025 + 0.033 * opening)
            } else if sticks && (open || grazing) {
                (0.033 + 0.114 * opening, 0.036 + 0.039 * opening)
            } else if sticks {
                (0.018 + 0.073 * opening, 0.013 + 0.044 * opening)
            } else if open {
                (
                    (0.12 + 0.065 * self.depth) * (0.55 + 0.67 * opening),
                    0.035 + 0.046 * opening,
                )
            } else {
                (
                    0.035 + 0.042 * self.depth,
                    0.026 + 0.016 * self.depth + 0.022 * opening,
                )
            };
            for (metal, amount) in old.blend(new, self.blend) {
                if amount <= 0. {
                    continue;
                }
                let edge = if sticks {
                    0.48 + 0.42 * opening
                } else if cell {
                    0.55 + 0.53 * opening
                } else {
                    0.91 + 0.20 * opening
                };
                let colour = edge * (1. + 0.21 * self.shading);
                rack.sound(
                    2,
                    0,
                    Event {
                        zone: metal.zone,
                        ratio: metal.speed + detune,
                        level: metal.level
                            * gain
                            * amount
                            * if cell {
                                0.72
                            } else if sticks {
                                0.72 + 0.18 * opening
                            } else {
                                1.
                            },
                        pan,
                        delay,
                        pitch: 0,
                        env: Envelope::drum(
                            metal.cutoff * colour,
                            if sticks {
                                0.00145
                            } else if open {
                                0.0024
                            } else {
                                0.00195
                            },
                            gate * metal.length,
                            release * metal.length,
                        ),
                    },
                );
            }
        }
        if let Some((gain, spread)) = hits.clap {
            use sampler::{BACKBEAT, FRAME, HAND, NINE_TOP, RIM, SKIN, SNARE};
            let (zone, scale, second, level) = match self.ground {
                crate::development::Ground::Figure => (RIM[0], 1.19, sampler::BONGO[variant], 0.43),
                crate::development::Ground::Pedal => (
                    HAND[0],
                    0.18 + 0.32 * self.depth,
                    sampler::LOOSE[variant],
                    1.47 + self.depth * 1.01,
                ),
                _ => match family {
                    0 => (NINE_TOP[0], 0.52, SKIN[variant], 0.36),
                    1 => (SNARE[0], 0.48, HAND[0], 0.25),
                    2 => (NINE_TOP[2], 0.42, SKIN[variant], 0.27),
                    3 => (RIM[0], 0.78, SKIN[variant], 0.47),
                    4 | 5 | 7 => (RIM[0], 0.62, SKIN[variant], 0.48),
                    6 => (SNARE[1], 0.31, RIM[0], 0.23),
                    8 | 9 => (SKIN[variant], 0.68, BACKBEAT[variant], 0.31),
                    10 => (HAND[0], 0.46, SKIN[variant], 0.32),
                    11 => (HAND[0], 0.56, SNARE[0], 0.19),
                    12 => (NINE_TOP[3], 0.40, HAND[0], 0.39),
                    13 => (NINE_TOP[1], 0.30, SKIN[variant], 0.24),
                    14 => (HAND[0], 0.61, NINE_TOP[3], 0.19),
                    15 => (FRAME[variant], 0.55, HAND[0], 0.41),
                    _ => unreachable!(),
                },
            };
            let wood = self.ground == crate::development::Ground::Figure;
            let crisp = self.ground == crate::development::Ground::Pedal;
            let round = if wood {
                0.35
            } else if crisp {
                1.44
            } else {
                1.
            };
            // Place the same short rim against a tuned drum partial.
            // The two decay together before the next ostinato stroke.
            let note = crate::harmony::in_register(self.tuning + 7, 54);
            let speed = if wood {
                440. * 2f32.powf((note - 69) as f32 / 12.) / 217.
            } else {
                [1.08, 1.13, 0.952, 1., 0.84, 0.93, 1., 1.05][kind]
            };
            rack.sound(
                1,
                0,
                Event {
                    zone,
                    ratio: speed + detune,
                    level: gain * scale,
                    pan: -0.044,
                    delay: self.offset[1] + 0.001 * spread,
                    pitch: 0,
                    env: Envelope::drum(
                        8500. * round,
                        if wood { 0.00032 } else { 0.00065 },
                        0.063,
                        0.031,
                    ),
                },
            );
            rack.sound(
                1,
                0,
                Event {
                    zone: second,
                    ratio: if wood {
                        speed * 1.42 + detune
                    } else if crisp {
                        1.11 + detune
                    } else {
                        1.02 + detune
                    },
                    level: gain * level * (0.52 + spread * 0.68),
                    pan: if crisp { 0.21 } else { 0.28 },
                    delay: self.offset[1]
                        + if wood {
                            0.0006 + 0.001 * spread
                        } else if crisp {
                            0.0008 + 0.001 * spread
                        } else {
                            0.0012 + 0.0018 * spread
                        }
                        + 0.0006 * r.unit(),
                    pitch: 0,
                    env: if wood {
                        Envelope::drum(3120., 0.00063, 0.011, 0.0098)
                    } else if crisp {
                        Envelope::drum(13900., 0.0005, 0.022 + 0.021 * self.depth, 0.018)
                    } else {
                        Envelope::drum(7850. * round, 0.00074, 0.047, 0.034)
                    },
                },
            );
        }
        if let Some(detail) = hits.detail {
            let (z, amp, pan, mut ratio, mut env) = match detail {
                Detail::Pickup(v) if matches!(family, 1 | 6 | 11 | 14) => (
                    sampler::MARACA[0],
                    v * 0.95,
                    -0.41,
                    0.88 + detune,
                    Envelope::drum(9800., 0.00075, 0.035, 0.015),
                ),
                Detail::Pickup(v) => (
                    if matches!(kind, 0 | 1 | 5) {
                        sampler::SAND[variant]
                    } else {
                        sampler::SHAKER[(r.next() as usize) % 4]
                    },
                    v * if kind == 2 || kind == 6 { 1.47 } else { 0.96 },
                    0.46,
                    0.91 + detune,
                    Envelope::drum(12200., 0.0007, 0.036, 0.026),
                ),
                Detail::Tap(v) if self.ground == crate::development::Ground::Changes => (
                    if hits.palm {
                        sampler::MUTED[variant]
                    } else {
                        sampler::CONGA[variant]
                    },
                    v * if hits.palm { 1.35 } else { 1.13 },
                    if hits.palm { -0.37 } else { 0.21 },
                    if hits.palm { 1.07 } else { 1.22 } + detune,
                    Envelope::drum(4550., 0.001, 0.088, 0.046),
                ),
                Detail::Tap(v) if hits.palm && family < 4 => (
                    if family.is_multiple_of(2) {
                        sampler::MUTED[variant]
                    } else {
                        sampler::FRAME[variant]
                    },
                    v * 1.24,
                    -0.19,
                    1.02 + detune,
                    Envelope::drum(7200., 0.00032, 0.046, 0.029),
                ),
                Detail::Tap(v) if self.skin.is_some() && family < 4 => {
                    let pressure = self.skin.unwrap();
                    let (zone, base, pan) = match family {
                        0 => (sampler::CONGA[variant], 0.74, -0.32),
                        1 => (sampler::BONGO[variant], 0.78, 0.21),
                        2 => (sampler::LOG[variant], 1.29, -0.26),
                        _ => (sampler::TOM[0], 0.84, 0.25),
                    };
                    let pitch = base * (0.91 + 0.14 * pressure) + detune;
                    (
                        zone,
                        v * 0.80,
                        pan,
                        pitch,
                        Envelope::drum(
                            1950. + 2230. * pressure,
                            0.0011,
                            0.028 + 0.054 * pressure,
                            0.032 + 0.037 * pressure,
                        ),
                    )
                }
                Detail::Tap(v) if family == 3 => (
                    sampler::BONGO[variant],
                    v * 1.1,
                    0.23,
                    1.13 + detune,
                    Envelope::drum(6300., 0.00032, 0.054, 0.032),
                ),
                Detail::Tap(v) if matches!(family, 6 | 11) => (
                    sampler::TOM[0],
                    v * 0.68,
                    0.19,
                    0.91 + detune,
                    Envelope::drum(3100., 0.0014, 0.048, 0.047),
                ),
                Detail::Tap(v) if matches!(family, 2 | 9 | 15) => (
                    sampler::TOM[1],
                    v * 0.58,
                    -0.29,
                    0.84 + detune,
                    Envelope::drum(3900., 0.001, 0.045, 0.024),
                ),
                // A resonant electronic clave in a bare techno bar
                // sounds like a repeated lead. Keep the wood and knock.
                Detail::Tap(v) if family == 1 => (
                    sampler::WOOD[variant],
                    v * 0.41,
                    0.25,
                    0.68 + detune,
                    Envelope::drum(2970., 0.0008, 0.026, 0.020),
                ),
                Detail::Tap(v) if family == 13 => (
                    sampler::CLAVE[0],
                    v * 0.21,
                    0.35,
                    0.87 + detune,
                    Envelope::drum(3400., 0.00075, 0.008, 0.006),
                ),
                Detail::Tap(v) if family / 4 == 2 => (
                    sampler::BONGO[variant],
                    v * 0.91,
                    0.28,
                    0.71 + detune,
                    Envelope::drum(4300., 0.0005, 0.067, 0.045),
                ),
                Detail::Tap(v) if family / 4 == 1 => (
                    sampler::LOG[variant],
                    v * 0.82,
                    -0.36,
                    1.4 + detune,
                    Envelope::drum(5200., 0.0005, 0.071, 0.053),
                ),
                Detail::Tap(v) if matches!(kind, 0 | 4) => (
                    sampler::MUTED[variant],
                    v * 1.31,
                    0.27,
                    1.09 + detune,
                    Envelope::drum(4300., 0.0006, 0.062, 0.027),
                ),
                Detail::Tap(v) if matches!(kind, 5 | 7) => (
                    sampler::WOOD[variant],
                    v * 0.51,
                    0.25,
                    0.75 + detune,
                    Envelope::drum(6900., 0.00034, 0.03, 0.016),
                ),
                Detail::Tap(v) if matches!(kind, 1 | 3) => (
                    sampler::CONGA[variant],
                    v * 1.33,
                    0.42,
                    1.06 + detune,
                    Envelope::drum(3600., 0.00071, 0.057, 0.048),
                ),
                Detail::Tap(v) => (
                    sampler::RIM[0],
                    v * 0.96,
                    0.37,
                    0.90 + detune,
                    Envelope::drum(7600., 0.00013, 0.035, 0.017),
                ),
            };
            if matches!(detail, Detail::Tap(_)) {
                env.attack += 0.0021;
                env.low *= 0.79;
                if self.skin.is_some() {
                    env.gate *= 0.77;
                    env.release *= 0.72;
                }
            }
            if hits.palm {
                ratio *= 1.13;
                env.gate *= 0.52;
                env.release *= 0.56;
            }
            rack.sound(
                3,
                0,
                Event {
                    zone: z,
                    ratio,
                    level: amp,
                    pan,
                    delay: self.offset[3] + 0.001 * r.unit(),
                    pitch: 0,
                    env,
                },
            );
        }
    }
}
impl Circuit {
    pub fn retain(&mut self, mask: u16, w: &Wave) {
        self.keys.choke(mask, 0.045, w.rate);
        self.riff.choke(mask, 0.055, w.rate);
        self.low.choke(mask, 0.024, w.rate);
    }
    #[inline]
    pub fn process(&mut self) -> (Frame, Frame, Frame) {
        // A control step or a direct strike starts the rack. Keep its
        // filters running across rests and subsequent score changes.
        if !self.started {
            return ([0.; 2], [0.; 2], [0.; 2]);
        }
        self.cutoff += self.smooth * (self.goal - self.cutoff);
        let mut key = self.keys.sum(0.26 + 0.74 * self.cutoff);
        self.field.colour(&mut key, self.smooth);
        (
            self.low.sum(0.67 + 0.33 * self.cutoff),
            key,
            self.riff.sum(0.35 + 0.65 * self.cutoff),
        )
    }
    #[inline]
    pub fn drums(&mut self, pulse: f32, out: &mut Frame, contact: &mut Frame) {
        if !self.started {
            return;
        }
        self.kick_envelope *= self.release;
        self.pump += self.duck_attack * (self.kick_envelope - self.pump);
        let kick = self.kicks.sum(1.);
        // Excite one centred mode of the drum from its own attack. No
        // free-running sub oscillator and no extra note on the grid.
        let resonance = self.shell.split(kick[0], self.shell_hz, 0.255).1 * self.shell_level;
        self.attack *= self.snap;
        let mut h = self.hats.sum(1.);
        let p = self.percs.sum(1.);
        // Tilt only the moving cymbal, never the snare, room or low end.
        // A soft dip below the edge keeps the stick from whistling.
        self.edge_mix += self.smooth * (self.edge_goal - self.edge_mix);
        if self.edge_mix > 0.0001 {
            for (x, edge) in h.iter_mut().zip(&mut self.hat_edge) {
                let (body, band) = edge.split(*x, self.hat_corner, 1.15);
                let top = *x - body - band * 1.15;
                *x += self.edge_mix * (1.78 * top - 0.057 * body + 0.61 * band);
            }
        }
        for i in 0..2 {
            // Round just the stick and metal. Let the sustain follow a
            // loud stroke without keying a compressor on the kick.
            let strike = h[i] + p[i];
            self.bronze[i] += self.rounding * (strike - self.bronze[i]);
            let body = self.bronze[i];
            let top = pulse * 1.10 * body / (1. + 376. * body * body).sqrt();
            contact[i] += top;
            self.tip[i] += self.soft * (kick[i] - self.tip[i]);
            let edge = kick[i] - self.tip[i];
            out[i] += top + pulse * (0.89 * kick[i] + self.attack * edge + resonance);
        }
    }
}

#[cfg(test)]
impl Circuit {
    pub fn occupancy(&mut self, elapsed: u32) -> [usize; 6] {
        [
            self.low.elapse(elapsed),
            self.keys.elapse(elapsed),
            self.riff.elapse(elapsed),
            self.kicks.elapse(elapsed),
            self.hats.elapse(elapsed),
            self.percs.elapse(elapsed),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulse_opening_ducks_held_notes_without_instantaneous_gain_steps() {
        for rate in [44100., 48000., 96000.] {
            let mut unit = Circuit::default();
            let mut hands = Hands {
                tuning: 31,
                ..Default::default()
            };
            hands.hit(
                Hits {
                    kick: Some(0.145),
                    ..Default::default()
                },
                Random::new(8),
                &mut Rack {
                    cast: Default::default(),
                    live: Some((&mut unit, rate)),
                    slot: &mut Default::default(),
                },
            );
            let mut previous = 0.;
            let mut peak = 0f32;
            for _ in 0..(0.25 * rate) as u32 {
                unit.drums(1., &mut [0.; 2], &mut [0.; 2]);
                let gain_step = (unit.pump - previous).abs();
                assert!(gain_step <= 550. / rate, "duck jump {gain_step} at {rate}");
                peak = peak.max(unit.pump);
                previous = unit.pump;
            }
            assert!(peak > 0.68 && peak <= 1. && unit.pump < 0.12);
        }
    }

    #[test]
    fn nine_electronic_voices_change_the_shape_of_the_same_strike() {
        let w = Wave::new(48000.);
        let mut previous: Vec<Vec<f32>> = Vec::new();
        for mode in 0..9 {
            let mut hands = Hands {
                tone: mode,
                ..Default::default()
            };
            let mut unit = Circuit {
                cutoff: 0.63,
                ..Default::default()
            };
            let struck = Strike {
                mark: Default::default(),
                pitch: 62,
                level: 0.12,
                velocity: 0.92,
                seconds: 0.26,
                colour: 0.69,
                pan: 0.,
            };
            hands.key(
                struck,
                &Keyboard::single(Patch::Clavi, struck),
                false,
                &mut Random::new(234),
                &mut Rack {
                    cast: Default::default(),
                    live: Some((&mut unit, w.rate)),
                    slot: &mut Default::default(),
                },
            );
            let mut data: Vec<_> = (0..8400).map(|_| unit.process().1[0]).collect();
            let norm = data.iter().map(|x| x * x).sum::<f32>().sqrt();
            assert!(norm > 0.1);
            for x in &mut data {
                *x /= norm;
            }
            for other in &previous {
                let distance = data
                    .iter()
                    .zip(other)
                    .map(|(x, y)| (x - y).powi(2))
                    .sum::<f32>()
                    .sqrt();
                assert!(distance > 0.03, "{mode}, distance={distance}");
            }
            previous.push(data)
        }
    }
}
