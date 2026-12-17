//! The rhythm section keeps its footing for an entire phrase. The step
//! masks are shared by the sound, the animated score and the forecast.
use super::{Ground, Mix, Pulse, Role, Strike, Track};
use crate::{
    harmony::in_register,
    instruments::club::{Detail, Hits},
    rhythm::{Art, Value, fit, gap},
};

impl Track {
    pub(in crate::pulse) fn first_beat(&self) -> u8 {
        if self.development.ground == Ground::Figure {
            self.map.sections[1].end
        } else if self.development.ground == Ground::Pedal {
            self.development.drum_entry()
        } else {
            0
        }
    }
}

impl Pulse {
    pub(super) fn write_rhythm(&mut self, tr: Track, m: Mix) {
        use Ground::*;
        use Role::*;
        let d = tr.development;
        let now = tr.moment;
        let age = now.at;
        let odd = age % 2 == 1;
        let end = age % 8 == 7;
        let pair = (d.pattern % 4) as usize;
        let link = self.next.is_some();
        let phrase = if link { Mix } else { now.role };
        let cut = matches!(phrase, Space | Suspend);
        let away = cut && now.left <= 2;
        let high = matches!(phrase, Crest | Recall);
        let foot = tr.first_beat();
        let damping = self.bass_damping();
        let intro = tr.age == u32::from(age);
        let outgoing = self
            .next
            .filter(|b| b.development.ground == Figure)
            .map(|b| self.plan.blend - b.age)
            .filter(|&n| n <= 4);
        let exchange = self
            .next
            .is_some_and(|b| b.age == self.transition.swap(self.plan.blend));
        let s = &mut self.sequence;
        let root = self.chord.bass;
        let density = age >= foot + 8;
        let dark = age < 8 || cut;
        s.relax = cut;
        match d.ground {
            Figure => {
                if link || age >= foot && !cut {
                    s.kick = 0x1111;
                }
                if link || density && !cut || phrase == Space && now.offset >= 8 {
                    s.hats = 0x4444;
                    if high {
                        s.open = if odd { 0x4000 } else { 0x0040 };
                        s.shaker = [0x2222, 0x8888, 0x2288, 0x8228][pair];
                    }
                }
                if link || age >= foot + 16 && (!cut || phrase == Suspend && now.left > 2) {
                    s.clap = 0x1010;
                }
                if age >= 8 && !(away && phrase == Suspend) || link {
                    s.bass = if !odd && (now.left > 1 || link) {
                        1
                    } else if high && age % 8 == 7 && d.pattern.is_multiple_of(2) {
                        1 << 10
                    } else {
                        0
                    };
                    if phrase == Suspend && now.left <= 4 {
                        s.bass = 0;
                    }
                }
            }
            Pedal => {
                let bar = if link {
                    tr.development
                        .pedal_rhythm(crate::movement::Moment { role: Mix, ..now })
                } else {
                    let super::Bar::Pedal(score) = tr.parts[tr.age as usize % 4] else {
                        unreachable!()
                    };
                    score.rhythm
                };
                s.kick = bar.kick;
                s.clap = bar.backbeat;
                s.bass = bar.bass;
                s.hats = bar.hats;
                s.open = bar.open;
            }
            Changes => {
                if !cut || link {
                    s.kick = 0x1111;
                    s.hats = if dark {
                        0x4444 | [0x1111, 0x1010, 0x0101, 0x1111][pair]
                    } else if link {
                        0x5555
                    } else {
                        // A light left-hand stroke answers the strong
                        // right. Keep the main eighths under the solo.
                        0x5555
                            | if odd {
                                [0x0882, 0x8808, 0x080a, 0x0828][pair]
                            } else {
                                [0x8208, 0x0880, 0x8288, 0x8880][pair]
                            }
                    };
                    if age >= 8 || link || !intro {
                        s.clap = 0x1010;
                    }
                    if age >= 16 || link {
                        s.open = if high && age % 4 == 3 {
                            0x4444
                        } else if odd {
                            0x4004
                        } else {
                            0x0040
                        };
                        if !end && (high || age % 4 == 1 || age % 4 == 3) {
                            s.skins = [0x0920, 0x8800, 0x8040, 0x0a00][pair];
                        }
                        if high {
                            s.shaker = [0x2222, 0x2200, 0x8822, 0x8088][pair];
                        }
                    }
                } else if phrase == Space {
                    // Second break: shed bass then kick, keep the hats
                    // counting. A short backbeat fill clears for a piano
                    // pickup on the last two beats. No extra noise voice.
                    if now.left > 4 {
                        s.kick = 0x1111;
                    }
                    if now.left > 1 {
                        s.hats = 0x4444;
                        s.open = if odd { 0x0404 } else { 0x0040 };
                        if now.left < 5 {
                            s.clap = if now.left == 2 { 0x7410 } else { 0x1010 };
                            s.skins = if now.left == 4 { 0x0202 } else { 0x0080 };
                        }
                    }
                } else if now.left > 2 {
                    s.hats = if now.offset < 4 { 0x4444 } else { 0x4040 };
                    if now.left == 3 {
                        s.skins = 0x5400;
                    }
                }
                if link || (age >= 8 || !intro) && (!cut || phrase == Suspend && now.offset < 4) {
                    s.bass = if odd {
                        [0x4449, 0x4849, 0x4941, 0x4489][pair]
                    } else {
                        // Keep one syncopation singing across the kick.
                        [0x0089, 0x0049, 0x0485, 0x0449][pair]
                    };
                    if age % 4 == 3 {
                        s.bass = (s.bass & 0x0fff) | 0x4000;
                    }
                    if !link && !cut {
                        // Keep a recognisable kick-to-bass delay. Develop
                        // the end of the line in four-bar questions.
                        let turn = (age / 4 + d.voicing) % 4;
                        if age % 4 == 2 {
                            s.bass =
                                (s.bass & 0x01ff) | [0x2200, 0x4400, 0x0800, 0x2800][turn as usize];
                        } else if age % 8 == 7 && now.left > 1 {
                            s.bass =
                                (s.bass & 0x00ff) | [0x5200, 0x4900, 0x4400, 0x4800][turn as usize];
                        } else if odd && turn == 1 {
                            s.bass &= !0x003e;
                        }
                    }
                    if phrase == Close && now.left <= 8 {
                        s.bass &= 0x04ff;
                    }
                }
            }
            Cell => {
                debug_assert!(link);
                s.kick = 0x1111;
                s.bass = 0x0444;
                s.hats = 0x4444;
                s.clap = 0x1010;
            }
        }
        if end && !link && !dark && now.left == 1 {
            // The pickup before a break belongs to the theme.
            s.kick &= 0x0fff;
            s.hats &= 0x0fff;
            s.clap &= 0x0fff;
            s.skins = 0;
        }
        if away && d.ground != Pedal && !(phrase == Space && d.ground == Changes) {
            s.clap = 0;
            if now.left == 1 {
                s.hats = 0;
                s.shaker = 0;
                s.skins = 0;
                s.bass = 0;
            }
        }
        if link {
            s.bass &= 0x0fff;
            if d.ground == Pedal && !exchange {
                s.bass &= !s.kick;
            } else {
                s.bass |= 1;
            }
            if self.current.development.ground == Pedal && d.ground == Figure {
                // The figure enters without a backbeat. A lone rim
                // here would announce a rhythm the new piece withholds.
                s.clap = 0;
                if self.next.is_some_and(|b| b.age % 2 == 1) {
                    s.kick = 0x0101;
                }
            }
            s.skins = 0;
            s.shaker = 0;
        }
        // A brief hand-drum pickup carries the tempo across the
        // release. The notes can still exclude it at their real onsets.
        if d.ground == Changes && !link && age % 4 == 3 && !cut && age >= 16 {
            s.skins = if end { 0xa400 } else { 0x4800 };
        }
        s.open &= s.hats;
        s.wanted = s.open;
        s.skins_raw = s.skins;
        s.shake_raw = s.shaker;
        s.skins &= !(s.clap | s.kick);
        s.shaker &= !(s.clap | s.kick | s.skins | s.hats);
        // Prepare the *actual* opening on the incoming deck. A naked
        // figure needs room before the boundary, a house groove carries
        // its low part through it. A brief cue still owns the swap beat.
        if let Some(left) = outgoing {
            s.clap &= if left == 4 { 0x0110 } else { 0 };
            s.hats &= match left {
                4 => 0x4444,
                3 => 0x4040,
                2 => 0x0404,
                _ => 0,
            };
            s.open &= s.hats;
            s.kick &= match left {
                4 => 0x1111,
                3 => 0x0111,
                2 => 0x0101,
                _ => 0x0001,
            };
            if left == 1 && !exchange {
                s.bass = 0;
            }
            s.relax = left <= 2;
        }
        self.lines.low.fill(None);
        for at in 0..16u8 {
            if s.bass & (1 << at) == 0 {
                continue;
            }
            let room = gap(s.bass, at);
            let pick = at >= 12;
            let (pitch, units, touch, force) = match d.ground {
                Figure => (
                    root,
                    if at == 0 && !link && now.left > 1 {
                        // A pickup on step 11 of the next bar takes
                        // the string back six sixteenths before the end.
                        if high && age % 8 == 6 && d.pattern.is_multiple_of(2) {
                            52
                        } else {
                            64
                        }
                    } else {
                        fit(32, room * 2)
                    },
                    0.984,
                    if at == 0 { 1. } else { 0.67 },
                ),
                Pedal => {
                    // The whole cell stays on one pitch. Let the end of
                    // each held note go just before the next drum.
                    if cut {
                        if phrase == Suspend {
                            (root + 12, 64, 0.94, 0.51)
                        } else {
                            (root, 64, 0.96, 0.32)
                        }
                    } else {
                        let floor = gap(s.kick | s.bass, at);
                        // Sustain the second downbeat through part of the
                        // long rest. The pickup still owns its own attack.
                        let length = if !odd || at != 0 {
                            6
                        } else if !link && d.bass_alone(now) {
                            12
                        } else {
                            8
                        };
                        let units = fit(length, floor * 2);
                        let force = if exchange && at == 0 {
                            0.31
                        } else if odd {
                            match at {
                                0 => 1.03,
                                4 => 0.62,
                                6 => 1.,
                                10 => 0.90,
                                12 => 0.96,
                                _ => 0.83,
                            }
                        } else {
                            match at {
                                2 => 0.99,
                                6 => 0.86,
                                8 => 0.71,
                                10 => 0.96,
                                _ => 0.85,
                            }
                        };
                        let gate =
                            if s.kick & (1u16.checked_shl(u32::from(at + floor)).unwrap_or(0)) != 0
                            {
                                0.82
                            } else {
                                0.96
                            };
                        (root, units, gate, force)
                    }
                }
                Changes => {
                    let walking = !link && !cut && odd && pick && now.left > 1 && s.bass >> at == 1;
                    let n = if at == 0 {
                        in_register(root, if age % 4 == 3 { 31 } else { 36 })
                    } else if at <= 3 {
                        in_register(self.chord.support, 34)
                    } else if at == 6 || at == 7 {
                        // Place the ninth well above the drum, only when
                        // permitted by this chord. Never assume a major ninth.
                        if self.chord.contains(root + 2) && (odd || age.is_multiple_of(4)) {
                            in_register(root + 2, 36)
                        } else {
                            in_register(root, 34)
                        }
                    } else if walking {
                        // Aim for the upcoming root from the nearest
                        // current chord tone, never through a foreign key.
                        let next = tr.harmonic_pair((age as usize / 2 + 1) % 4).bass;
                        [self.chord.color, self.chord.guide, self.chord.support]
                            .map(|n| in_register(n, 33))
                            .into_iter()
                            .min_by_key(|&n| (n - next).abs() + if n == next { 8 } else { 0 })
                            .unwrap()
                    } else if pick || odd && at >= 9 && age % 4 == 1 {
                        in_register(
                            if age % 4 == 1 {
                                self.chord.color
                            } else {
                                self.chord.support
                            },
                            35,
                        )
                    } else {
                        in_register(self.chord.guide, 33)
                    };
                    let pressed = (n - root).rem_euclid(12) == 0 || at == 6 || at == 7;
                    (
                        n,
                        (room * 2).min(if pressed {
                            17
                        } else if pick {
                            4
                        } else {
                            6
                        }),
                        if pressed {
                            if room >= 6 { 0.79 } else { 0.92 }
                        } else if room < 3 {
                            0.71
                        } else {
                            0.85
                        },
                        if pressed {
                            1.
                        } else if n == root + 12 {
                            0.72
                        } else {
                            0.85
                        },
                    )
                }
                Cell => (root, fit(5, room * 2), 0.85, 0.85),
            };
            let mark = if at % 4 != 0 && units > (4 - at % 4) * 2 {
                Value::sync(at, units)
            } else {
                Value::new(units, if pick { Art::Pickup } else { Art::Line })
            };
            let gate = mark.play(at, 60. / m.bpm, self.swing, touch);
            let gain = match d.ground {
                Figure => 0.092,
                Pedal => 0.115,
                Changes => 0.104,
                Cell => 0.074,
            } * force
                * (0.93 + 0.09 * now.pressure)
                * (1. - 0.27 * damping);
            self.lines.low[at as usize] = Some((
                Strike {
                    pitch,
                    velocity: force,
                    mark,
                    seconds: gate.seconds,
                    level: gain,
                    colour: if d.ground == Pedal {
                        let hand = if odd {
                            match at {
                                0 => 1.,
                                6 => 0.88,
                                10 => 1.0,
                                12 => 0.74,
                                _ => 0.42,
                            }
                        } else {
                            match at {
                                2 => 0.62,
                                6 => 0.5,
                                8 => 0.38,
                                10 => 0.85,
                                _ => 0.53,
                            }
                        };
                        let early = (1. - f32::from(age.saturating_sub(6)) / 8.).clamp(0., 1.);
                        hand * (0.68 + 0.32 * early)
                    } else {
                        0.21 + 0.24 * now.pressure
                    },
                    pan: if d.ground == Pedal {
                        if odd { -0.47 } else { 0.49 }
                    } else {
                        0.
                    },
                },
                if d.ground == Changes {
                    if at == 0 {
                        19
                    } else if (pitch - root).rem_euclid(12) == 2 {
                        20
                    } else if odd && pick && !cut && !link && now.left > 1 && s.bass >> at == 1 {
                        21
                    } else {
                        22
                    }
                } else if pitch == root {
                    if at == 0 { 5 } else { 6 }
                } else if pitch == root + 12 {
                    13
                } else if (pitch - self.chord.color).rem_euclid(12) == 0 {
                    9
                } else {
                    12
                },
            ));
        }
    }
    pub(in crate::pulse) fn shape_hits(&self, lower: Track, s: u8, d: &mut Hits) {
        let now = lower.moment;
        let loud = matches!(now.role, Role::Recall | Role::Crest);
        let first = lower.first_beat();
        let (kick, clap, hat) = match lower.development.ground {
            Ground::Figure => (
                if now.at < first + 8 { 0.77 } else { 0.94 },
                if loud { 1.18 } else { 0.94 },
                if loud { 0.83 } else { 0.46 },
            ),
            Ground::Pedal => {
                let late = now.role == Role::Recall;
                let open = if now.role == Role::Rise {
                    (f32::from(now.offset) / f32::from(now.offset + now.left)).min(1.)
                } else if loud {
                    1.
                } else if now.role == Role::Close {
                    f32::from(now.left) / f32::from(now.left + now.offset)
                } else {
                    0.
                };
                // In the close, sparse surroundings expose the backbeat.
                // Follow the phrase down instead of accenting the last
                // isolated stroke more than the returning drum.
                let tail = if now.role == Role::Close {
                    0.52 + 0.48 * open
                } else {
                    1.
                };
                (
                    if s == 14 { 1.24 } else { 1.04 },
                    if now.role == Role::Suspend {
                        1.46
                    } else {
                        (1.16 + 0.42 * open) * tail
                    },
                    if late {
                        1.14
                    } else if now.role == Role::Suspend {
                        0.92
                    } else {
                        0.47 + 0.61 * open
                    },
                )
            }
            Ground::Changes => (
                1.00,
                1.32,
                if loud {
                    1.18
                } else if now.at < 8 {
                    0.77
                } else {
                    1.06
                },
            ),
            _ => return,
        };
        if let Some(k) = &mut d.kick {
            *k *= kick;
            if let Some(next) = self
                .next
                .filter(|_| self.current.development.ground == Ground::Pedal)
            {
                let beat = (16 * next.age + u32::from(s)) as f32;
                *k *= 0.77 + 0.23 * (beat / 32.).min(1.);
            }
            if let Some(next) = self.next.filter(|b| b.development.ground == Ground::Figure) {
                let left = self.plan.blend - next.age;
                if left < 4 {
                    *k *= 0.19 + 0.20 * left as f32;
                }
            }
        }
        if let Some((a, _)) = &mut d.clap {
            *a *= clap;
            if self.next.is_some() {
                *a *= 1. - 0.33 * self.bass_damping();
                if lower.development.ground == Ground::Pedal && self.sequence.figure == 0 {
                    *a *= 0.54;
                }
            }
            if now.role == Role::Space
                && now.left == 2
                && lower.development.ground == Ground::Changes
            {
                *a *= 1.39
                    * match s {
                        10 => 0.43,
                        12 => 0.82,
                        13 => 0.48,
                        _ => 0.91,
                    };
            }
        }
        if let Some((h, open)) = &mut d.hat {
            let shade = |ground| match ground {
                Ground::Changes => 0.77,
                Ground::Pedal => 0.81,
                Ground::Figure => 0.46,
                Ground::Cell => 1.,
            };
            *h *= self.next.map_or(hat, |tr| {
                shade(self.current.development.ground) * (1. - self.cross)
                    + shade(tr.development.ground) * self.cross
            });
            if let Some(next) = self
                .next
                .filter(|_| self.current.development.ground == Ground::Pedal)
            {
                let beat = (16 * next.age + u32::from(s)) as f32;
                *h *= 0.32 + 0.68 * (beat / 48.).min(1.);
            }
            if lower.development.ground == Ground::Changes {
                if matches!(now.role, Role::Space) && now.left <= 4 {
                    *h *= 1.15;
                }
                if s % 4 == 2 {
                    // Release the pedal over a pair of bars. The foot
                    // closes the cymbals on the kick. Let the hand speak
                    // in the holes, with one lift before the next phrase.
                    let phase = usize::from((now.at % 2) * 4 + s / 4);
                    let accent = [1.03, 0.86, 0.94, 1.05, 0.84, 1.04, 0.96, 1.11][phase];
                    let wind = &self.lines.other;
                    let pickup = (wind.attacks >> s) & 3 != 0;
                    let held = wind.heard(s).left > 0.;
                    let stroke = if pickup {
                        0.51
                    } else if held {
                        0.68
                    } else if *open {
                        1.07
                    } else {
                        0.88
                    };
                    *h *= accent * stroke;
                    // Let the edge ring in a gap. Under a syllable the
                    // tip alone keeps time, without a second shaker.
                    d.aperture = if *open {
                        0.29 + 0.51 * d.aperture
                    } else if pickup || held {
                        0.58 * d.aperture
                    } else {
                        0.65 * d.aperture + 0.17 * now.pressure
                    };
                } else {
                    *h *= if s.is_multiple_of(4) {
                        if now.at < 8 { 0.20 } else { 0.39 }
                    } else if now.at % 8 >= 6 {
                        0.84
                    } else {
                        0.63
                    };
                }
            } else if lower.development.ground == Ground::Pedal {
                // Closed tip on the downbeat, the shoulder on the offbeat.
                let phrase = if now.offset.is_multiple_of(2) {
                    1.
                } else {
                    0.88
                };
                *h *= if s.is_multiple_of(4) { 0.47 } else { phrase };
                d.aperture *= if *open { 0.5 } else { 0.68 };
            }
        }
        if let Some(Detail::Pickup(g)) = &mut d.detail {
            *g *= if s % 4 == 3 { 0.74 } else { 0.58 };
        }
    }
}
