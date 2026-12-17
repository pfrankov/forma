//! Perform a single written line. The second hand can lengthen a
//! scheduled stroke. There is no second search for a tune in the gaps.
use super::{Keyboard, Mix, Pulse, Strike, Track, melody::duration};
use crate::development::pedal::PedalBar;
use crate::{decision::Rule, rhythm::Value, trace::Rank};

impl Pulse {
    pub(super) fn write_pedal(
        &mut self,
        tr: Track,
        bar: PedalBar,
        line: u16,
        reprise: bool,
        mix: Mix,
    ) {
        let m = tr.moment;
        let phrase = bar.parts[1];
        debug_assert_eq!(line, bar.parts[0]);
        debug_assert_eq!(line & phrase, 0);
        let root = self.chord.bass;
        let beat = self.manual.beat;
        let light = 0.14 * (mix.light - 0.5);
        let strength = 0.91 + 0.16 * mix.energy;
        let scene = (bar.colour + light).clamp(0., 1.);
        let drift = (f32::from(m.at % 32) * std::f32::consts::TAU / 32. + tr.phase).sin();
        let side = tr.sway * 0.05 + drift * 0.11;
        let mut notes = line;
        while notes != 0 {
            let step = notes.trailing_zeros() as u8;
            notes &= notes - 1;
            let timing = self.timing(step, mix, self.bar.wrapping_mul(16) + u32::from(step));
            let centre = root + bar.interval(step);
            let pitch = if reprise {
                i32::from(self.lines.source[usize::from(m.offset)][step as usize])
            } else {
                centre
            };
            let (mut force, mut colour) = bar.touch(step);
            let previous = self.manual.heard(step).pitch;
            let muted = !bar.exposed
                && !bar.cadence
                && !bar.turn
                && previous == pitch
                && self.manual.attacks != 0
                && bar.ties & (1 << step) == 0;
            if muted {
                force *= 0.68;
                colour *= 0.55;
            }
            let end = bar.cadence && step == 8;
            let mut gate = if end {
                Value::new(28, crate::rhythm::Art::Landing).play(step, beat, self.swing, 0.91)
            } else {
                duration(
                    step,
                    line | phrase,
                    beat,
                    self.swing,
                    bar.hold(step),
                    if muted { 0.58 } else { 0.92 },
                )
            };
            if bar.exposed {
                gate.note.art = crate::rhythm::Art::Damped;
            } else if m.role == super::Role::Recall && m.offset < 16 && gate.note.across == 0 {
                gate.note.art = crate::rhythm::Art::Harmonic;
            }
            if bar.turn && step == 8 {
                gate = Value::new(2, crate::rhythm::Art::Short).play(step, beat, self.swing, 0.79);
            }
            let len = usize::from(gate.note.units.div_ceil(2));
            let mut space = self.lines.bass_window(step, len);
            space.union(self.lines.other.occupied(step, len + 1));
            let mut rank = Rank::search(Rule::Ostinato, pitch..=pitch, pitch, previous).select(
                self.chord,
                space,
                |_| 0,
            );
            if rank.count == 0. {
                continue;
            }
            rank.original = centre as f32;
            if previous > 0 {
                rank.interval = (pitch - previous) as f32;
            }
            let weight = if bar.exposed {
                0.60
            } else if end {
                0.95
            } else if step == 8 && bar.rhythm.backbeat != 0 {
                0.78
            } else if pitch >= root + 24 {
                if step == 0 { 0.80 } else { 0.66 }
            } else {
                1.
            };
            let note = Strike {
                pitch,
                level: 0.098 * bar.distance * force * weight * strength * (1. - 0.30 * colour),
                mark: gate.note,
                seconds: gate.seconds,
                velocity: force,
                colour: if bar.exposed {
                    0.025
                } else {
                    (colour + light).clamp(0., 1.)
                },
                pan: side
                    + (0.22 + 0.082 * colour)
                        * (step as f32 * 0.77 + m.at as f32 * 0.92 + tr.phase).sin(),
            };
            let k = Keyboard::single(tr.keyboard(), note).with_choice(rank);
            self.manual.write_across(step, k, timing.delay[5]);
            if reprise {
                self.lines.remembered[step as usize] = self.lines.source_bar + m.offset;
            }
        }
        self.sequence.harmony = self.manual.attacks;
        self.sequence.raw = phrase;
        self.sequence.free = phrase;
        self.sequence.limit = phrase.count_ones() as u8;
        if phrase != 0 {
            let step = phrase.trailing_zeros() as u8;
            let pitch = root + bar.interval(step) + 12;
            let timing = self.timing(step, mix, self.bar.wrapping_mul(16) + u32::from(step));
            let gate = if bar.exposed {
                // The last eighth in the high register carries over
                // the returning downbeat; the head stays in its seat.
                Value::new(24, crate::rhythm::Art::Pickup).play(step, beat, self.swing, 0.94)
            } else {
                duration(step, phrase, beat, self.swing, 32, 0.97)
            };
            let len = usize::from(gate.note.units.div_ceil(2)) + 1;
            let mut space = self.manual.occupied(step, len);
            space.union(self.lines.bass_window(step, len));
            let previous = self.lines.other.heard(step).pitch;
            let mut rank = Rank::search(Rule::Augment, pitch..=pitch, pitch, previous).select(
                self.chord,
                space,
                |_| 0,
            );
            if rank.count > 0. {
                rank.original = (pitch - 12) as f32;
                let note = Strike {
                    pitch,
                    level: if bar.exposed {
                        0.036
                    } else {
                        (0.025 + 0.049 * scene) * strength
                    },
                    mark: gate.note,
                    seconds: gate.seconds,
                    velocity: 0.73,
                    colour: 0.20 + 0.71 * scene,
                    pan: -side,
                };
                let k = Keyboard::single(tr.shadow(), note).with_choice(rank);
                self.lines.other.write_across(step, k, timing.delay[6]);
            }
        }
        self.sequence.figure = self.lines.other.attacks;
        self.sequence.blocked = phrase & !self.sequence.figure;
        self.sustain(bar.string.map(|v| root + v), scene);
    }
}
