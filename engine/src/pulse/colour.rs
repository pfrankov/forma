//! A second keyboard plays one grip on a structural attack. Plan after
//! both hands so the reeds can ring through the written spaces without
//! changing the melody, its fingering, the ostinato or the echo.
use super::{Pulse, Style};
use crate::{
    development::Ground,
    harmony::{Chord, Spacing, bit, distance},
    instruments::{Strike, club::Keyboard},
    movement::Role,
    rhythm::{Art, Value},
};

#[derive(Default, Clone, Copy)]
pub(super) struct Colour {
    pub at: u16,
    pub fingers: [Option<Strike>; 4],
    pub lead: i32,
    previous: [i32; 3],
    bowed: bool,
}

#[derive(Default, Copy, Clone)]
struct Grip {
    keys: [i32; 5],
    count: usize,
    tones: u16,
}
impl Grip {
    fn include(&mut self, pitch: i32) {
        if pitch != 0 && self.tones & bit(pitch) == 0 && self.count < self.keys.len() {
            self.keys[self.count] = pitch;
            self.count += 1;
            self.tones |= bit(pitch);
        }
    }

    // A third and seventh mark the change of harmony. Once present,
    // favour the ninth, and keep common tones in their old register.
    fn extend(&mut self, chord: Chord, space: Spacing, previous: [i32; 3], size: usize) {
        let first = self.count;
        for _ in first..size {
            let mut best = None;
            for p in 48..=75 {
                if !chord.contains(p) || self.tones & bit(p) != 0 || !space.clear(p) {
                    continue;
                }
                let played = &self.keys[..self.count];
                if played.iter().any(|&n| {
                    distance(n, p) == 1 || n.abs_diff(p) < if n.min(p) < 54 { 4 } else { 3 }
                }) {
                    continue;
                }
                let shift = previous
                    .iter()
                    .filter(|n| **n != 0)
                    .map(|n| (n - p).abs())
                    .min()
                    .unwrap_or(0);
                let degree = if bit(p) == bit(chord.guide) {
                    0
                } else if bit(p) == bit(chord.color) {
                    1
                } else if bit(p) == bit(chord.bass + 2) {
                    3
                } else if bit(p) == bit(chord.bass) {
                    5
                } else {
                    7
                };
                let cost = degree * 3 + (p - 63).abs() + shift * 2;
                if best.is_none_or(|(old, _)| cost < old) {
                    best = Some((cost, p));
                }
            }
            let Some((_, p)) = best else {
                break;
            };
            self.include(p);
        }
    }
}

impl Pulse {
    pub(super) fn write_colour(&mut self) {
        let tr = self.current;
        let m = tr.moment;
        let previous = if tr.age == 0 {
            [0; 3]
        } else {
            self.colour.previous
        };
        let carrying = self.colour.bowed && tr.age != 0;
        self.colour = Colour {
            previous,
            bowed: self.lines.write && self.lines.bow.at != 0,
            ..Default::default()
        };
        if carrying
            || self.colour.bowed
            || self.next.is_some()
            || matches!(
                m.role,
                Role::Space | Role::Suspend | Role::Close | Role::Mix
            )
        {
            return;
        }
        let ground = tr.development.ground;
        let extended = self.lines.write;
        let lead_mask = match ground {
            Ground::Figure if self.manual.attacks == 0 => self.lines.other.attacks,
            Ground::Pedal if m.at < 9 => return,
            Ground::Cell if tr.style == Style::Minimal && m.at < 8 => return,
            _ => self.manual.attacks,
        };
        if lead_mask == 0 {
            return;
        }
        let phase = m.offset % 4;
        let exposed = ground == Ground::Figure && m.role == Role::Theme;
        let peak = matches!(m.role, Role::Crest | Role::Recall);
        // Let the arpeggio finish a sentence by itself. An answer
        // enters later in its bar than the first harmonic statement.
        if phase == 3 || (phase == 1 && !exposed && !peak && m.pressure < 0.6) {
            return;
        }
        let target = match phase {
            0 => 0,
            1 if exposed => 8,
            1 => 4,
            _ => {
                if tr.development.pattern.is_multiple_of(2) {
                    4
                } else {
                    8
                }
            }
        };
        let mut candidates = lead_mask;
        let mut chosen = None;
        while candidates != 0 {
            let at = candidates.trailing_zeros() as u8;
            candidates &= candidates - 1;
            let hand = if let Some(group) = self.manual.at(at) {
                if extended {
                    group
                } else {
                    self.touch(at, tr, group)
                }
            } else {
                self.lines.other.at(at).unwrap()
            };
            let lead = hand.top();
            let size = hand.notes.iter().flatten().count();
            if (!extended || ground == Ground::Changes) && size < 2 {
                continue;
            }
            let weight = 3 * size
                + usize::from(lead.mark.units.min(12))
                + if at == target {
                    12
                } else if at.is_multiple_of(4) {
                    4
                } else {
                    0
                };
            if chosen.is_none_or(|(w, _, _)| weight > w) {
                chosen = Some((weight, at, hand));
            }
        }
        if let Some((_, at, hand)) = chosen {
            self.grip(at, hand, peak);
        }
    }

    fn grip(&mut self, at: u8, hand: Keyboard, peak: bool) {
        let tr = self.current;
        let m = tr.moment;
        let lead = hand.top();
        let long = self.lines.write;
        let ground = tr.development.ground;
        let units = match ground {
            Ground::Figure if self.manual.at(at).is_none() => 16,
            Ground::Figure => lead.mark.units.clamp(8, 16),
            Ground::Pedal => {
                if m.offset.is_multiple_of(4) {
                    12
                } else {
                    8
                }
            }
            _ => lead.mark.units.clamp(4, 12),
        };
        let units = units.min(2 * (16 - at));
        let window = units.div_ceil(2) as usize;
        let mut space = self.manual.occupied(at, window);
        let mut chord = Grip::default();
        for note in hand.notes.iter().flatten() {
            chord.include(note.pitch);
        }
        let mut bass = 0;
        if long {
            space.union(self.lines.other.occupied(at, window));
            space.union(self.lines.bass_window(at, window));
            if let Some(k) = self.lines.other.at(at) {
                chord.include(k.top().pitch);
            }
            bass = self.lines.sounding_bass[at as usize];
        } else {
            for (i, note) in self.low_line.iter().enumerate() {
                let pitch = note.pitch;
                if pitch > 0 && i <= at as usize {
                    bass = pitch;
                }
                if pitch > 0 && i >= at as usize && i < at as usize + window {
                    space.bass(pitch);
                }
            }
            // A harmonic accent is decided after the main lane is
            // written. Its added pitches also reserve their real keys.
            if let Some((step, grip)) = self.sequence.accent
                && step >= at
                && usize::from(step - at) < window
            {
                for key in [grip.low, grip.mid, grip.high] {
                    if key > 0. {
                        space.reserve(key as i32);
                        space.avoid_neighbours(key as i32);
                    }
                }
            }
            if let Some(other) = self.support {
                let step = self.sequence.reply.target;
                if step.abs_diff(at) <= units.div_ceil(2) {
                    space.reserve(other.top().pitch);
                    space.avoid_neighbours(other.top().pitch);
                }
                if step == at {
                    chord.include(other.top().pitch);
                }
            }
        }
        if bass > 0 {
            space.bass(bass);
        }
        let existing = chord.count;
        let previous = self.colour.previous;
        let goal = if m.offset.is_multiple_of(4) && (peak || m.pressure > 0.52 || m.at == 0) {
            5
        } else {
            4
        };
        if existing == 1 {
            let basis = self.chord.around(lead.pitch, previous, space, bass, 3);
            for pitch in [basis.low, basis.mid, basis.high] {
                chord.include(pitch as i32);
            }
        }
        chord.extend(self.chord, space, previous, goal);
        // A colour can resolve before the rest of the grip. For example,
        // B flat may still sound over G for a beat if A comes only later.
        let held = chord.tones;
        let short = units.min(8);
        if long && short < units && chord.count < goal {
            let slots = usize::from(short.div_ceil(2));
            let mut room = self.manual.occupied(at, slots);
            room.union(self.lines.other.occupied(at, slots));
            room.union(self.lines.bass_window(at, slots));
            chord.extend(self.chord, room, previous, goal);
        }
        if chord.count == existing || chord.count < 3 {
            return;
        }
        let pitches = &mut chord.keys[existing..chord.count];
        pitches.sort_unstable();

        let energy = (0.87 + 0.36 * m.pressure) / (pitches.len() as f32).sqrt();
        let touch = 0.47 + 0.36 * m.pressure;
        self.colour.at = 1 << at;
        self.colour.lead = lead.pitch;
        self.colour.previous = [0; 3];
        for (i, &pitch) in pitches.iter().enumerate() {
            let pan = if pitches.len() == 1 {
                -0.2
            } else {
                -0.49 + 0.98 * i as f32 / (pitches.len() - 1) as f32
            };
            if i < 3 {
                self.colour.previous[i] = pitch;
            }
            let length = if held & bit(pitch) != 0 { units } else { short };
            let gate = Value::new(length, Art::Line).play(at, self.manual.beat, self.swing, 0.88);
            self.colour.fingers[i] = Some(Strike {
                pitch,
                pan,
                mark: gate.note,
                seconds: gate.seconds,
                level: energy
                    * match ground {
                        Ground::Figure if m.role == Role::Theme => 0.066,
                        Ground::Figure => 0.073,
                        Ground::Pedal => 0.078,
                        Ground::Changes => 0.043,
                        Ground::Cell => 0.037,
                    }
                    * (1. - 0.08 * i as f32),
                velocity: touch,
                colour: 0.43 + 0.45 * m.pressure,
            });
        }
    }
}
