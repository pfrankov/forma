//! Project the subject at three rates: small repeating strokes, a sustained
//! four-bar breath and a swung answer. Only one voice improvises at a time.
use super::{
    Ground, Keyboard, Line, Mix, Moment, Pulse, Role, Strike, Track,
    chart::{crossfade, jazz_window},
};
use crate::{
    development::resolve,
    harmony::in_register,
    instruments::club::Patch,
    rhythm::{Art, Value, fit, gap},
    synth::Random,
};

pub(super) fn duration(
    at: u8,
    mask: u16,
    beat: f32,
    swing: f32,
    limit: u8,
    touch: f32,
) -> crate::rhythm::Gate {
    let room = gap(mask, at) * 2;
    let n = if room <= limit {
        room
    } else {
        fit(limit, room)
    };
    let value = if !at.is_multiple_of(4) && n > (4 - at % 4) * 2 && touch > 0.86 {
        Value::sync(at, n)
    } else {
        Value::new(
            n,
            if n <= 2 {
                Art::Short
            } else if n == room {
                Art::Line
            } else {
                Art::Landing
            },
        )
    };
    let mut time = value.play(at, beat, swing, touch);
    if n == room {
        time.seconds = time
            .seconds
            .min(crate::rhythm::span(at, room, beat, swing) - 0.013);
    }
    time
}

fn ordinal(mask: u16, s: u8, m: Moment) -> usize {
    let n = (mask & ((1 << s) - 1)).count_ones() as usize;
    if m.offset % 4 == 3 && gap(mask, s) + s == 16 {
        5
    } else {
        (n + (m.offset % 4) as usize * 2) % 6
    }
}

/// The first half of a pair states the figure. In the second half
/// the hand leans towards the next bass instead of starting over.
/// A played eighth can occupy its whole slot, or just brush the string.
fn stroke(m: Moment, mask: u16, at: u8) -> (u8, f32, f32) {
    let answer = m.offset % 2 == 1;
    let lead = if answer { 8 } else { 0 };
    if m.role == Role::Theme && gap(mask, at) >= 4 {
        (8, 0.79, 0.94)
    } else if at == lead {
        (4, 0.91, 1.12)
    } else if gap(mask, at) > 2 {
        (4, 0.84, 1.)
    } else if at == 14 && answer {
        (2, 0.55, 0.46)
    } else if at.is_multiple_of(4) {
        (4, 0.65, if answer && at < lead { 0.70 } else { 0.91 })
    } else {
        (2, 0.61, if answer && at < lead { 0.50 } else { 0.65 })
    }
}

impl Pulse {
    pub(super) fn write_melody(&mut self, tr: Track, other: Track, m: Mix) {
        use Ground::*;
        let now = tr.moment;
        let link = self.next.is_some();
        let beat = 60. / m.bpm.max(38.);
        let reprise = !link && self.lines.recall_at(now).is_some();
        let copy = self.lines.source[usize::from(now.offset.min(1))];
        let chart = tr.parts[tr.age as usize % 4];
        let [keys, part] = chart.parts();
        let harmony = if let Some(next) = self.next {
            // With no running part available, keep the most recent
            // voicing, or foreshadow the next harmony in longer notes.
            // One gesture per two bars; never on the low handoff.
            if other.development.ground == Changes
                && tr.development.extended()
                && tr.line() != Line::Rhythm
                && next.age.is_multiple_of(2)
                && next.age != self.transition.swap(self.plan.blend)
            {
                let phrase = usize::from(tr.development.voicing);
                [0x0004, 0x0020, 0x0040, 0x0008][phrase]
            } else {
                0
            }
        } else if reprise {
            copy.into_iter()
                .enumerate()
                .fold(0, |m, (i, p)| if p != 0 { m | (1 << i) } else { m })
        } else {
            keys
        };
        let raw = if let Some(next) = self.next {
            let length = self.plan.blend;
            let left = length - next.age;
            if next.age == self.transition.swap(length) {
                0
            } else if next.development.ground == Figure && self.incoming_figure() && left <= 4 {
                if self.current.development.ground == Pedal {
                    // The first two notes already belong to the incoming
                    // figure. Fill the intervening eighths over four bars.
                    match left {
                        4 => 0x0101,
                        3 => 0x1111,
                        2 => 0x1515,
                        _ => 0x5555,
                    }
                } else {
                    0x5555
                }
            } else if tr.line() == Line::Rhythm {
                0
            } else {
                crossfade(other)
            }
        } else {
            part
        };
        self.manual.advance(beat, self.swing);
        self.lines.other.advance(beat, self.swing);
        self.lines.remembered = [0; 16];
        self.lines.inversions.fill(Default::default());
        // Write the actual melody first. While a reed carries it the
        // piano arranges *under* the reed. When a pluck accompanies it
        // the same register reservation runs in the other direction.
        if !link && let super::Bar::Pedal(score) = chart {
            self.write_pedal(tr, score, harmony, reprise, m);
        } else if other.development.ground == Changes {
            self.write_second(other, raw, m);
            self.write_keys(tr, harmony & !self.lines.other.attacks, reprise, m);
        } else {
            self.write_keys(tr, harmony, reprise, m);
            self.write_second(other, raw, m);
        }
        if !link && other.development.ground == Changes {
            // The foot closes before a wind pickup and stays down
            // through a run. Keep the written offbeat on the tip.
            let wind = self.lines.other.attacks;
            self.sequence.open &= !(wind | (wind >> 1));
        }
        let hands = self.sequence.harmony | self.sequence.figure;
        self.sequence.skins &= !hands;
        self.sequence.shaker &= !(self.sequence.skins | hands);
    }

    fn write_keys(&mut self, tr: Track, harmony: u16, reprise: bool, m: Mix) {
        use Ground::*;
        use Role::*;
        let now = tr.moment;
        let d = tr.development;
        let copy = self.lines.source[usize::from(now.offset.min(1))];
        let beat = self.manual.beat;
        let raw = self.lines.other.attacks;
        let pickup = d.ground == Changes && now.role == Space && now.left == 1;
        let key_solo = pickup
            || d.ground == Changes
                && matches!(now.role, Rise | Crest | Recall)
                && !jazz_window(tr)
                && (now.offset < 16 || now.role == Crest && now.offset < 24);
        let comp = d.ground == Changes && !key_solo;
        let low_swells =
            d.ground == Figure && (now.role == Response || now.role == Rise && now.offset < 16);
        let ch = self.chord;
        let mut prev = self.manual.heard(0).pitch;
        let mut prior = 0;
        let early = matches!(now.role, Theme | Response);
        let rest = matches!(now.role, Suspend | Space);
        for at in 0..16u8 {
            if harmony & (1 << at) == 0 {
                continue;
            }
            let timing = self.timing(at, m, self.bar.wrapping_mul(16) + u32::from(at));
            let mut rng = Random::at(self.performance, self.bar, 0x300 + u32::from(at));
            let i = ordinal(harmony, at, now);
            let register = if low_swells {
                43
            } else if key_solo {
                61
            } else if self.next.is_some() && !comp {
                52
            } else {
                54
            };
            let mut goal = if pickup {
                // Answer the first steps of the theme in reverse order,
                // leading back into the original register.
                let index = (harmony >> at).count_ones() as usize;
                let tones = self.lines.source[0].into_iter().filter(|p| *p != 0);
                let Some(target) = tones.cycle().nth(index - 1) else {
                    continue;
                };
                i32::from(target)
            } else if key_solo {
                d.song(now, i, tr.direction().action, 68)
            } else {
                d.arc(now, i, tr.direction().action, register)
            };
            if key_solo && prev > 0 && self.manual.attacks != 0 {
                goal = prev + (goal - prev).clamp(-5, 5);
            }
            if d.ground == Figure {
                // Lengthen the accented notes of the same hand. Its
                // opening contour stays recognisable an octave higher.
                let n = d.figure(now, [0, 2, 3, 1, 2, 0][i], 0);
                goal = if low_swells {
                    if at == 0 {
                        ch.bass + 12
                    } else {
                        in_register(n, 50)
                    }
                } else {
                    let root = in_register(n, 56);
                    let root = if matches!(now.role, Crest | Recall) && now.offset >= 8 {
                        root + [0, 2, 5, 2, 0, -2][i] + if now.offset >= 16 { 3 } else { 0 }
                    } else {
                        root
                    };
                    if now.offset % 8 >= 4 && i == 2 {
                        root + 5
                    } else {
                        root
                    }
                };
            }
            let (bottom, top) = if low_swells {
                (41, 62)
            } else if comp {
                if raw != 0 { (57, 64) } else { (59, 69) }
            } else if key_solo {
                (58, 79)
            } else {
                (55, 74)
            };
            let recalled = reprise && copy[at as usize] > 0;
            if recalled {
                goal = i32::from(copy[at as usize]);
            }
            let (bottom, top) = if recalled {
                (bottom.min(goal), top.max(goal))
            } else {
                (bottom, top)
            };
            let length = if low_swells {
                if at == 0 {
                    if now.offset % 4 == 2 { 16 } else { 8 }
                } else {
                    12
                }
            } else if key_solo {
                12
            } else if comp || now.offset.is_multiple_of(2) {
                16
            } else {
                12
            };
            // When the wind speaks, the piano replies with a short
            // shell. A repeated grip releases early for the next one.
            let release = if low_swells {
                0.96
            } else if comp {
                if raw != 0 {
                    0.47
                } else if self.manual.attacks != 0 {
                    0.53
                } else {
                    0.84
                }
            } else if key_solo && harmony >> at == 1 {
                if now.offset % 4 >= 2 { 0.72 } else { 0.90 }
            } else {
                0.982
            };
            // The late grip anticipates the downbeat. Both bars
            // belong to one harmony and the answer has no re-attack.
            let gate = if comp && now.role == Theme && at >= 13 && self.next.is_none() {
                Value::sync(at, 8).play(at, beat, self.swing, 0.92)
            } else {
                duration(at, harmony, beat, self.swing, length, release)
            };
            let room = usize::from(gate.note.units.div_ceil(2)) + 1;
            let mut other = self.lines.other.occupied(at, room);
            other.union(self.lines.bass_window(at, room - 1));
            let mut blocked = other;
            if key_solo && !recalled && prior != 0 && prev != prior && i != 5 {
                blocked.exclude(prior);
            }
            let rank = resolve(
                ch,
                bottom..=top,
                goal.clamp(bottom, top),
                prev,
                blocked,
                self.manual.attacks == 0 || recalled,
            );
            if rank.count == 0. {
                continue;
            }
            let n = rank.note();
            let close = prev > 0 && (prev - n).abs() <= 7;
            let emphasis = if key_solo {
                if gap(harmony, at) == 1 {
                    0.62
                } else if harmony >> at == 1 {
                    0.76
                } else if n > prev && prev != 0 {
                    1.04
                } else {
                    0.82
                }
            } else if i == 0 || i == 5 {
                1.
            } else {
                0.84
            };
            let stage = if matches!(now.role, Recall | Crest) {
                1.
            } else if early {
                0.66
            } else {
                0.82
            };
            let shade = (0.13
                + 0.54 * stage
                + 0.22 * now.pressure
                + 0.29 * (m.light - 0.5)
                + 0.052 * rng.signed())
            .clamp(0.06, 1.);
            let amp = self.form.strength
                * emphasis
                * (0.98 + 0.055 * rng.signed())
                * if rest { 0.91 } else { 1. };
            let long = if low_swells { 0.103 } else { 0.081 };
            let weight = if self.next.is_some() {
                if comp { 0.046 } else { 0.038 }
            } else if key_solo {
                0.088
            } else if comp {
                if raw != 0 { 0.049 } else { 0.067 }
            } else {
                long
            };
            let mut line = Keyboard::single(
                tr.keyboard(),
                Strike {
                    pitch: n,
                    mark: gate.note,
                    seconds: gate.seconds,
                    level: weight * amp,
                    pan: tr.sway * 0.34,
                    velocity: (0.58 + 0.37 * stage) * emphasis,
                    colour: shade,
                },
            )
            .with_choice(rank);
            if close && self.manual.attacks != 0 && !comp {
                line.from = prev;
            }
            if comp || key_solo && !pickup && gate.note.units >= 7 && at < 9 {
                let next = ch.under(n, self.lines.previous, other);
                self.lines.inversions[at as usize] = next;
                self.lines.previous = [next.low as i32, next.mid as i32, n];
                let top = line.top();
                let strength = if key_solo {
                    0.36
                } else if raw != 0 {
                    0.55
                } else {
                    0.74
                };
                for (i, pitch) in [next.low, next.mid].into_iter().enumerate() {
                    if pitch > 0. {
                        line.notes[i + 1] = Some(Strike {
                            pitch: pitch as i32,
                            level: top.level * strength * (1. - i as f32 * 0.10),
                            pan: if i == 0 { -0.33 } else { 0.32 },
                            velocity: top.velocity * 0.78,
                            seconds: top.seconds * 0.98,
                            colour: top.colour * 0.72,
                            ..top
                        });
                    }
                }
            }
            self.manual.write_across(at, line, timing.delay[5]);
            prior = prev;
            prev = n;
            if recalled && i32::from(copy[at as usize]) == n {
                self.lines.remembered[at as usize] = self.lines.source_bar + now.offset;
            }
        }
        self.sequence.harmony = self.manual.attacks;
    }

    fn write_second(&mut self, other: Track, raw: u16, m: Mix) {
        use Ground::*;
        use Role::*;
        let ch = self.chord;
        let beat = self.manual.beat;
        let link = self.next.is_some();
        let figure = other.development;
        let pos = other.moment;
        let solo = figure.ground == Changes;
        let rest = matches!(pos.role, Suspend | Space);

        self.sequence.raw = raw;
        self.sequence.free = raw;
        self.sequence.limit = raw.count_ones() as u8;

        self.lines.echo = match figure.ground {
            Figure => {
                if link {
                    if self.incoming_figure() {
                        0.25 + 0.47 * self.cross
                    } else {
                        0.60 - 0.33 * self.cross
                    }
                } else if rest {
                    0.66
                } else {
                    0.72
                }
            }
            _ => 0.,
        };
        let mut last = if solo {
            self.lines.other.heard(0).pitch
        } else {
            0
        };
        let mut earlier = 0;
        let mut pending = raw;
        while pending != 0 {
            let at = pending.trailing_zeros() as u8;
            pending &= pending - 1;
            let shown = matches!(pos.role, Suspend | Space) && pos.left <= 2;
            let i = ordinal(raw, at, pos);
            let mut random = Random::at(self.performance, self.bar, 0x130 + u32::from(at));
            let lift = if shown && pos.left == 1 {
                if at >= 10 { 2 } else { 1 }
            } else if shown && at >= 10 {
                1
            } else {
                0
            };
            let (goal, low, high) = if solo {
                let centre = if other.shadow() == Patch::Harmon {
                    66
                } else {
                    64
                };
                let n = figure.reprise(pos, i, other.direction().action, centre);
                (
                    n,
                    if other.shadow() == Patch::Harmon {
                        60
                    } else {
                        55
                    },
                    76,
                )
            } else {
                (
                    figure.figure(pos, at / 2, lift)
                        + if pos.role == Theme && pos.offset % 2 == 1 && at >= 8 {
                            7
                        } else {
                            0
                        },
                    47 + 12 * i32::from(lift),
                    70 + 10 * i32::from(lift),
                )
            };
            let group_end = pending == 0 || gap(raw, at) > 6;
            let take_breath = solo && group_end && pos.offset % 4 >= 2;
            let (units, touch, attack) = if take_breath {
                (8, 0.77, 1.)
            } else if solo {
                (12, 0.976, 1.)
            } else {
                stroke(pos, raw, at)
            };
            let gate = duration(at, raw, beat, self.swing, units, touch);
            let mut occupied = self
                .manual
                .occupied(at, usize::from(gate.note.units.div_ceil(2)) + 1);
            occupied.union(
                self.lines
                    .bass_window(at, usize::from(gate.note.units.div_ceil(2))),
            );
            let timing = self.timing(at, m, self.bar.wrapping_mul(16) + u32::from(at));
            // Resolve a pickup against the following downbeat too. A
            // short pluck at the previous bar line must not displace a
            // remembered pitch before the listener hears it.
            let end =
                super::Lane::<Keyboard>::reserve_until(beat, at, gate.seconds + timing.delay[6]);
            if end > 16 && !link && self.lines.source_bar != 0 {
                let next = match (pos.role, pos.offset, pos.left) {
                    (Space, _, 1) => Some(0),
                    (Recall, 0, _) => Some(1),
                    _ => None,
                };
                if let Some(half) = next {
                    for &note in &self.lines.source[half][..end - 16] {
                        if note > 0 {
                            occupied.reserve(i32::from(note));
                            occupied.avoid_neighbours(i32::from(note));
                        }
                    }
                }
            }
            let entry = self.lines.other.attacks == 0;
            let goal = if solo && !entry {
                last + (goal - last).clamp(-5, 5)
            } else {
                goal
            };
            if last > 0 && earlier != 0 && solo && earlier != last && i != 5 {
                // Avoid a mechanical two-note trill when the next event
                // is free to continue in the same direction.
                occupied.exclude(earlier);
            }
            if last > 0 && earlier == last {
                occupied.exclude(last);
            }
            let rank = resolve(
                ch,
                low..=high,
                goal.clamp(low, high),
                last,
                occupied,
                if solo { entry } else { at == 0 },
            );
            if rank.count == 0. {
                continue;
            }
            let pitch = rank.note();
            let step = (at / 2) as usize;
            let accent = if solo {
                // A short lead-in borrows its energy from the next
                // sustained note. An ascent leans on its destination,
                // while the second half of the answer trails away.
                let weight = if gap(raw, at) == 1 {
                    0.57
                } else if group_end {
                    if take_breath { 0.63 } else { 0.82 }
                } else if entry {
                    0.86
                } else if pitch > last {
                    1.02
                } else {
                    0.76
                };
                weight * if pos.offset % 8 >= 6 { 0.88 } else { 1. }
            } else {
                attack
            };
            let press = (0.13
                + 0.64 * pos.pressure
                + 0.16 * (0.16 * pos.at as f32 + 0.11 * f32::from(at) + other.phase).sin()
                + 0.3 * (m.light - 0.5)
                + 0.06 * random.signed()
                + f32::from(lift) * 0.21)
                .clamp(0.1, 1.);
            let amount = if solo { 0.095 } else { 0.067 };
            let behind = if solo {
                1.
            } else if self.manual.at(at).is_some() {
                0.51
            } else if self.manual.heard(at).left > 0. {
                0.76
            } else {
                1.
            };
            let introduce = if link
                && self.incoming_figure()
                && self.current.development.ground == Pedal
                && figure.ground == Figure
            {
                let entered = self.transition.figure(self.plan.blend);
                let count = other.age.saturating_sub(entered);
                (0.47 + 0.16 * count as f32 + 0.009 * f32::from(at)).min(1.)
            } else {
                1.
            };
            // A short lifted finger should not be louder than a held
            // key as the pattern reaches its highest register.
            let lift_weight = if figure.ground == Figure && !link {
                let upper = ((pitch - 55) as f32 / 12.).clamp(0., 1.);
                let strength = if at.is_multiple_of(4) { 0.94 } else { 0.73 };
                strength * (1. - upper * 0.29)
            } else {
                1.
            };
            let level = amount
                * lift_weight
                * introduce
                * behind
                * accent
                * if !link {
                    1.
                } else if self.incoming_figure() {
                    0.40 + 0.60 * self.cross
                } else {
                    0.87 - 0.55 * self.cross
                }
                * (0.96 + 0.06 * random.signed())
                * (1. - 0.16 * f32::from(lift));
            let note = Strike {
                pitch,
                mark: gate.note,
                seconds: gate.seconds,
                level,
                velocity: (0.61 + 0.36 * press) * accent,
                colour: if solo {
                    press
                } else {
                    (press + 0.72 * (accent - 0.70)).clamp(0.04, 1.)
                },
                pan: if solo {
                    0.12 * other.sway
                } else {
                    [0.55, -0.49, 0.28, -0.43, 0.40, -0.22, 0.46, -0.30][step]
                        + 0.067 * random.signed()
                },
            };
            let mut k = Keyboard::single(other.shadow(), note).with_choice(rank);
            if solo {
                // A fingering change continues the actual air column.
                // A detached note or a rest needs a fresh attack.
                let breath = self.lines.other.heard(at);
                if !entry && breath.left - timing.delay[6] >= -0.040 && last != pitch {
                    k.from = last;
                }
            }
            earlier = last;
            last = pitch;
            self.lines.other.write_across(at, k, timing.delay[6]);
        }
        self.sequence.figure = self.lines.other.attacks;
        self.sequence.blocked = raw & !self.sequence.figure;
    }
}
