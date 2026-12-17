//! All note and drum decisions for one sixteenth. No voice state or samples.
use super::{Mix, Pulse, Random, Style, Track, phrasing::Part};
use crate::instruments::{
    Strike,
    club::{ClubStep, Detail, Hits, Keyboard, Kit},
};

impl Pulse {
    fn accents(&self, s: u8, tr: Track, m: Mix, mut player: Random) -> Hits {
        let mut d = Hits::default();
        let h = self.house;
        let bar = tr.age;
        let close = bar % 8 == 7;
        let relax = self.sequence.relax;
        let at = |mask: u16| mask & (1 << s) != 0;
        // Taper the hands and foot before the arrangement thins out,
        // then bring the kit back over a phrase. Never pump the kick.
        use crate::movement::Role;
        let shape = tr.moment;
        let approaching = shape.left <= 2
            && matches!(
                tr.map.at(tr.age + u32::from(shape.left)).role,
                Role::Suspend | Role::Space
            );
        let turn = self.next.is_none() && tr.deep_turn().is_some();
        let lift = if self.next.is_some() {
            1. - 0.31 * self.bass_damping()
        } else if relax || turn {
            0.75
        } else if approaching {
            if shape.left == 2 { 0.9 } else { 0.72 }
        } else if shape.role == Role::Recall || shape.at < 4 {
            [0.75, 0.87, 0.94, 1.][usize::from(shape.offset.min(3))]
        } else {
            1.
        };
        let detail = (0.68 + 0.51 * m.energy) * lift;
        let echo = at(self.sequence.echo_accents);
        let accent = if at(self.sequence.motif.steps) && !at(self.sequence.harmony) {
            1.05
        } else {
            0.91
        };
        let key_attack = at(self.sequence.accents());
        if at(self.sequence.kick) {
            let force = if s == 0 {
                0.146
            } else if s == 8 {
                0.136
            } else {
                0.129
            };
            let end = if turn {
                // Retain the half-time floor, then recover the full
                // downbeat gradually on the way back from the break.
                let rise = f32::from(shape.offset.min(3)) / 3.;
                if s == 0 {
                    0.81 + 0.17 * rise
                } else {
                    0.52 + 0.32 * rise
                }
            } else if relax {
                if s == 0 {
                    0.94
                } else if s == 8 {
                    0.78
                } else {
                    0.32
                }
            } else if close && s == 12 {
                0.82
            } else {
                1.
            };
            let weight = if s.is_multiple_of(4) {
                let at = (s / 4) as usize;
                let pattern = [
                    [1.00, 0.97, 1.02, 0.98],
                    [1.02, 0.85, 0.94, 0.88],
                    [1.00, 0.91, 0.86, 1.03],
                    [1.02, 0.85, 0.96, 0.91],
                ][tr.drum];
                pattern[at]
            } else {
                0.75
            };
            d.kick = Some(force * (0.81 + 0.28 * m.energy) * end * weight);
        }
        // One pulse owns the low end. The two cymbal recordings can
        // dissolve through each other on that player's offbeats.
        let back = s == 6 || s == 14;
        let sync = self.accent.is_some_and(|a| a.at == s);
        if at(self.sequence.hats) {
            let strength = if s % 2 == 1 {
                if s % 4 == 3 { 0.42 } else { 0.25 }
            } else if back {
                1.
            } else {
                0.84 + 0.09 * h
            };
            let open = at(self.sequence.open);
            let lift = if sync {
                0.68
            } else if key_attack {
                0.76
            } else if open {
                0.97
            } else {
                1.
            };
            let kit = [0.98, 0.68, 0.84, 0.96][tr.style as usize];
            // When the bass leaves two strong notes, back its pickup
            // with the foot. Let the drum breathe in a long breakdown.
            let support = if relax {
                0.68 + 0.31 * tr.moment.pressure
            } else if at(self.sequence.bass) {
                0.86
            } else if s == 2 && tr.age % 2 == 1 {
                0.81
            } else {
                1.
            };
            let force =
                (0.082 + 0.050 * h + 0.019 * tr.shape) * strength * detail * kit * support * accent;
            // One long opening can lead to the turnaround. The other
            // strokes are half-closed with the foot. No extra random draw.
            let hit = player.unit();
            let accent = if (bar + u32::from(tr.program.rhythm)).is_multiple_of(3) {
                6
            } else {
                14
            };
            let breath = tr.moment.pressure;
            let aperture = if open {
                let base = if relax {
                    0.16
                } else if s == accent {
                    0.65
                } else if s == 6 || s == 14 {
                    0.34
                } else {
                    0.19
                };
                base + 0.27 * breath + 0.08 * hit
            } else {
                if s % 2 == 1 { 0.055 } else { 0.14 + 0.07 * hit }
            };
            d.aperture = aperture;
            let hand = if open {
                0.61 + 0.33 * aperture
            } else {
                0.94 + 0.35 * aperture
            };
            let mut stroke = force * (0.89 + 0.19 * hit) * lift * hand;
            if !tr.development.extended() {
                // A foot closing the hat under an occupied beat is quieter
                // and shorter. Let one edge ring in the bassist's rests.
                let foot = at(self.sequence.pedal);
                let under = at(self.sequence.bass | self.sequence.harmony | self.sequence.figure);
                let follows = at((self.sequence.bass | self.sequence.harmony) << 1);
                let pressure = if foot {
                    if back { 0.56 } else { 0.38 }
                } else if turn {
                    0.70
                } else if under {
                    0.59
                } else if follows {
                    0.76
                } else {
                    1.
                };
                stroke *= pressure;
                d.aperture *= pressure;
            } else if tr.development.ground == crate::development::Ground::Changes
                && !open
                && s == accent
                && !key_attack
                && !at(self.sequence.bass)
                && !relax
            {
                // Ease the pedal on a free upbeat without hitting harder.
                // The wind line can still close it in shape_hits.
                d.aperture = 0.28 + 0.07 * breath;
            }
            d.hat = Some((stroke, open));
        }
        if at(self.sequence.clap) {
            let weight = if key_attack {
                0.75
            } else if s == 4 && bar % 2 == 1 {
                0.84
            } else {
                1.
            };
            d.clap = Some((
                (0.044 + 0.024 * h)
                    * (0.46 + 0.54 * detail)
                    * weight
                    * if tr.style == Style::Minimal && s == 4 {
                        0.69
                    } else {
                        1.
                    }
                    * (0.94 + 0.15 * player.unit()),
                0.24 + 0.46 * h + 0.17 * tr.shape,
            ));
        }
        if at(self.sequence.skins) {
            // Palm and fingertip form one repeating conversation. The
            // short stroke leaves room when the next note follows quickly.
            let next = self.sequence.skins | self.sequence.bass | self.sequence.harmony;
            d.palm = (echo && bar % 4 == 3)
                || next & ((1u16 << s) << 1) != 0
                || (s / 4 + tr.program.rhythm + (bar % 2) as u8).is_multiple_of(3);
            d.detail = Some(Detail::Tap(
                // The hand drum can suggest a second pitched melody. Keep its
                // full accent for drum-led passages and soften audible flams
                // with a bass pickup or an adjacent keyboard attack.
                (0.037 + 0.004 * h)
                    * detail
                    * if tr.mechanical() { 0.78 } else { 1. }
                    * if echo {
                        1.06
                    } else if tr.mechanical() {
                        0.81
                    } else {
                        0.92
                    }
                    * if at(self.sequence.bass) { 0.80 } else { 1. }
                    * if at((self.sequence.harmony << 1) | (self.sequence.harmony >> 1)) {
                        0.87
                    } else {
                        1.
                    }
                    * if d.palm { 0.75 } else { 1.07 }
                    * if tr.style == Style::Deep {
                        0.87
                    } else if matches!(tr.kit(), 2 | 6) {
                        0.48
                    } else if tr.registration() == 1 && tr.style == Style::Minimal {
                        1.18
                    } else {
                        0.79
                    },
            ));
        } else if at(self.sequence.shaker) {
            let amount = if echo { 1. } else { 0.72 };
            let lock = if at(self.sequence.bass) { 1.12 } else { 0.85 };
            let pulse = (0.85 + 0.31 * player.unit()) * if s < 8 { 0.82 } else { 1. };
            d.detail = Some(Detail::Pickup(
                (0.042 + 0.025 * tr.shape) * detail * lock * amount * pulse,
            ));
        }
        self.shape_hits(tr, s, &mut d);
        d
    }

    // Plan the actual voicings and gate lengths before the bar begins.
    // The other hand can then see notes that have yet to enter.
    pub(super) fn score_harmony(&mut self, m: Mix) {
        let quarter = 60. / m.bpm.max(1.);
        self.quiet_steps = if let Some(s) = self.manual.attacks.checked_ilog2() {
            let previous = self.manual.at(s as u8).unwrap();
            let release = previous
                .notes
                .iter()
                .flatten()
                .map(|n| n.seconds)
                .fold(0., f32::max);
            (16. - s as f32 - release * 4. / quarter).max(0.)
        } else {
            (self.quiet_steps + 16.).min(32.)
        };
        self.manual.advance(quarter, self.swing);
        let mut tr = self.upper();
        let mut mask = self.sequence.harmony;
        let plan = self.continuation(tr);
        let mut connected = plan.is_some();
        while mask != 0 {
            let s = mask.trailing_zeros() as u8;
            mask &= mask - 1;
            let read = |at: u8, t: Track| {
                let clock = self.bar.wrapping_mul(16).wrapping_add(at as u32);
                self.high(
                    at,
                    t,
                    m,
                    quarter,
                    Random::at(self.performance, clock, 0),
                    match &plan {
                        Some(path) => Some(path[at as usize]).filter(|r| r.kind > 0.),
                        None => self.thread(t, at),
                    },
                )
                .expect("planned keyboard attack")
            };
            let mut keys = read(s, tr);
            let mut sung = tr;
            sung.subject.sung = [keys.top().pitch, tr.subject.sung[0]];
            if !connected && mask != 0 && self.manual.attacks != 0 {
                // The passing tone may change the preferred destination.
                // Re-rank once with the proposed connection. Keep it only
                // when both endpoints and the actual heard history agree.
                let at = mask.trailing_zeros() as u8;
                let next = read(at, sung);
                let mut join = keys;
                if self.connect(tr, s, &mut join, Some(next)) {
                    let mut check = sung;
                    check.subject.sung[0] = join.top().pitch;
                    if read(at, check).top().pitch == next.top().pitch {
                        connected = true;
                        keys = join;
                        sung = check;
                    }
                }
            }
            if let Some(previous) = self.manual.attacks.checked_ilog2() {
                let start = previous as u8;
                let hand = self.manual.at(start).unwrap();
                let before = hand.top();
                let note = keys.top();
                let until = crate::rhythm::span(start, 2 * (s - start), quarter, self.swing);
                if before.seconds + 0.037 >= until
                    && (1..=5).contains(&before.pitch.abs_diff(note.pitch))
                    && note.mark.units >= 3
                    && hand.patch == keys.patch
                    && self.form.response.is_none_or(|r| r.at != s)
                {
                    keys.from = before.pitch;
                }
            }
            if mask == 0 && self.can_tie(tr, s, keys) {
                let note = keys.notes.iter_mut().flatten().next().unwrap();
                note.mark = crate::rhythm::Value::new(2 * (16 - s) + 8, crate::rhythm::Art::Line);
                note.seconds = note.mark.play(s, quarter, self.swing, 0.97).seconds;
                self.sequence.tie = s + 1;
            }
            self.manual.write(s, keys, 0.);
            tr.subject.sung = sung.subject.sung;
        }
        let singer = if self.incoming_harmony() {
            self.next.as_mut().unwrap()
        } else {
            &mut self.current
        };
        singer.subject.sung = tr.subject.sung;
    }

    // The last finger of a pickup can stay down on the next harmony.
    // This only reads the next bar in the committed four-bar sentence.
    // An open gap, an edited ending and the next record stay untouched.
    fn can_tie(&self, tr: Track, step: u8, keys: Keyboard) -> bool {
        tr.style == Style::Deep
            && tr.age % 4 == 1
            && step >= 12
            && tr.phrase[2] == super::arrangement::Line::Hold
            && self.next.is_none()
            && self.bar < self.cue_at
            && tr.moment.left > 1
            && self.refrain.edit == super::refrain::Edit::Free
            && self.refrain.mask.count_ones() == 1
            && self.form.response.is_none()
            && self.history == 0
            && keys.notes.iter().flatten().count() == 1
            && keys.top().mark.across == 0
            && tr
                .harmonic_pair((tr.age % 8 / 2 + 1) as usize)
                .contains(keys.top().pitch)
    }

    // One audibly softer entrance on the upper deck. Start with the
    // rounded body, then admit the edge of the attack over the next bars.
    pub(super) fn arrival_softness(&self) -> f32 {
        let Some(next) = self.next else { return 0. };
        let handover = self.transition.harmony(self.plan.blend);
        if next.age < handover {
            return 0.;
        }
        let span = (self.plan.blend - handover).min(5);
        let t = ((next.age - handover) as f32 / span as f32).min(1.);
        (1. - t) * (1. - t) * (1. + 2. * t)
    }

    // The low hand changes independently of the keyboard. Soften the
    // contact on the departing string and open the new one over four bars.
    pub(super) fn bass_damping(&self) -> f32 {
        let Some(next) = self.next else {
            return 0.;
        };
        let cut = self.transition.swap(self.plan.blend);
        let t = if next.age < cut {
            (cut - next.age) as f32 / cut.min(3) as f32
        } else {
            (next.age - cut) as f32 / (self.plan.blend - cut).min(4) as f32
        }
        .min(1.);
        (1. - t) * (1. - t) * (1. + 2. * t)
    }

    // Play the written phrase with one touch across a chord. Store the
    // unscaled call in memory so that each recall gets exactly one contour.
    pub(super) fn return_weight(&self, s: u8) -> f32 {
        if self.sequence.harmony.trailing_zeros() != u32::from(s) {
            return 0.;
        }
        ((self.quiet_steps + f32::from(s) - 5.) / 19.).clamp(0., 1.)
    }
    pub(super) fn touch(&self, s: u8, tr: Track, mut hand: Keyboard) -> Keyboard {
        use super::arrangement::Line;
        let rest = self.return_weight(s);
        let pressure = tr.moment.pressure;
        let lead = hand.top();
        let melody = lead.pitch;
        if let Some((_, grip)) = self.sequence.accent.filter(|(at, _)| *at == s) {
            let finger = |pitch: f32, pan| {
                (pitch > 0.).then_some(Strike {
                    pitch: pitch as i32,
                    level: lead.level,
                    pan,
                    ..lead
                })
            };
            hand.notes = [finger(grip.low, -0.42), finger(grip.mid, 0.36), Some(lead)];
        }
        let chord = hand.notes.iter().flatten().count() > 1;
        let beat = 1 << s;
        let busy = (self.sequence.bass | self.sequence.clap) & beat != 0;
        let spread = match tr.line() {
            Line::Statement => 1.,
            Line::Reply => 0.93,
            Line::Passage | Line::Hold => 0.88,
            Line::Rhythm => 1.,
        };
        let body = match tr.style {
            Style::Minimal => {
                if tr.mechanical() {
                    0.96
                } else {
                    0.81
                }
            }
            Style::Dub => 0.94,
            Style::Deep => {
                if chord {
                    0.90
                } else {
                    0.92
                }
            }
            Style::House => {
                if chord {
                    0.91
                } else {
                    0.77
                }
            }
        };
        // Emphasise the return of a *shape*, not just its first note.
        // Give the inner voices a rounder body while keeping the top
        // in the same perspective when the chord loses a finger.
        let remembered = self.refrain.mask & beat != 0 && self.next.is_none();
        let phrase = if remembered || tr.moment.at < 2 {
            1.
        } else {
            0.88
        };
        let strength = body
            * phrase
            * spread
            * (0.90 + 0.15 * pressure)
            * (1. - 0.23 * rest)
            * if busy { 0.89 } else { 1. };
        for n in hand.notes.iter_mut().flatten() {
            // One melodic position, including pickups, repeated chords,
            // inversions, a recalled call and a single surviving finger.
            if n.pitch == melody && tr.style != Style::Minimal {
                n.pan = tr.sway * 0.65;
            }
            let high = ((n.pitch - 60) as f32 / 14.).clamp(0., 1.);
            let weight = if chord {
                let (lead, inside) = match tr.style {
                    Style::Minimal => (1.07, 0.63),
                    Style::Dub => (1.22, 0.94),
                    Style::Deep => (1.09, 0.86),
                    Style::House => (1.13, 0.79),
                };
                if n.pitch == melody {
                    lead
                } else {
                    n.colour *= 0.74;
                    n.velocity *= 0.82;
                    inside
                }
            } else if tr.style == Style::Minimal {
                1.20
            } else {
                1.04
            };
            n.level *= weight * strength * (1. - 0.19 * high);
            n.colour *= (0.80 + 0.19 * pressure) * (1. - 0.41 * rest) * (1. - 0.23 * high);
            n.velocity *= (0.88 + 0.12 * pressure) * (1. - 0.23 * rest);
        }
        // A second touch on a held ending shouldn't restart the call.
        if self.manual.attacks.trailing_zeros() == u32::from(s)
            && s == 0
            && self.quiet_steps < 1.5
            && hand.ranks[0].kind == crate::decision::Rule::Thread as u8 as f32
            && hand.ranks[0].previous == melody as f32
        {
            for n in hand.notes.iter_mut().flatten() {
                n.level *= 0.70;
                n.velocity *= 0.72;
                n.colour *= 0.72;
            }
        }
        // The dynamic belongs to one gesture. A third finger must not
        // triple the energy of a loud stop. The quieter voicings keep
        // their original dynamics and the balance inside never changes.
        if chord {
            let power: f32 = hand.notes.iter().flatten().map(|n| n.level * n.level).sum();
            let ceiling = 0.050 + 0.006 * pressure;
            let excess = power / (ceiling * ceiling) - 1.;
            if excess > 0. {
                let trim = (1. + 0.87 * excess).sqrt().recip();
                for n in hand.notes.iter_mut().flatten() {
                    n.level *= trim;
                }
            }
        }
        hand
    }
    pub fn step(&mut self, s: u8, m: Mix) -> ClubStep {
        let lower = self.primary();
        let primary = self.upper();
        // Throw only the last stab of a sparse phrase. The return
        // survives the next note without feeding the whole bus back.
        let strikes = self.sequence.harmony;
        let just_played = strikes & (1 << s) != 0;
        if s == 0 && self.next.is_some() {
            // Release a throw at a handover. A rest in the middle of
            // the same record must not cut off the ringing last chord.
            self.echo = self.echo.min(self.send + 0.65);
        }
        if just_played && !self.lines.write {
            let last = strikes >> s == 1;
            let room = last && self.leaves_space();
            let at = primary.moment;
            let before_break = room
                && at.left <= 2
                && matches!(
                    primary.map.at(primary.age + u32::from(at.left)).role,
                    crate::movement::Role::Suspend | crate::movement::Role::Space
                );
            let tail = match primary.style {
                Style::Dub if last => {
                    if room {
                        3.3
                    } else if primary.age % 4 == 3 {
                        2.5
                    } else {
                        1.6
                    }
                }
                // The reduced four-bar turn leaves the same space as its
                // approach. Let the last key carry through the rhythm bar.
                Style::Deep if before_break || (room && primary.deep_turn().is_some()) => 5.60,
                Style::House if before_break => 3.90,
                Style::Minimal if before_break => 2.40,
                Style::Deep if room => 2.45,
                Style::House if room => 1.64,
                Style::Minimal if room => 0.62,
                _ => 0.,
            };
            self.echo = (self.send + tail).min(7.2);
        }
        let kit = (s == 0).then(|| Kit {
            ground: lower.development.ground,
            keys_ground: primary.development.ground,
            figure_ground: self.other().development.ground,
            skin: (lower.mechanical() && self.next.is_none()).then_some(lower.moment.pressure),
            kick: lower.kit(),
            tuning: lower.kick_note(),
            top: [self.current, self.next.unwrap_or(self.current)]
                .map(|tr| (tr.kit(), tr.development.ground)),
            blend: self.cross,
            companion: if self.incoming_figure() {
                self.next.unwrap().program.tone
            } else {
                self.current.program.tone
            },
            depth: (lower.shape + 0.38 * (lower.moment.club().light - 0.5)).clamp(0.02, 0.98),
            tone: primary.program.tone,
            soften: self.arrival_softness(),
            bass_damping: self.bass_damping(),
        });
        // One moving cutoff is shared by all held notes in the phrase.
        let contour = self.contour();
        let sweep = 0.09
            + 0.54 * (contour.light - 0.5)
            + 0.77 * primary.shape
            + 0.36 * self.form.filter
            + 0.13 * (0.71 * primary.age as f32 + 0.044 * s as f32).sin();
        // Randomness is addressed by tick and by player. Adding a key
        // alters a coincident hat on purpose, but not the expression of
        // later notes or the plucking of the bassist.
        let clock = self.bar.wrapping_mul(16).wrapping_add(s as u32);
        let stream = |player| Random::at(self.performance, clock, player);
        let mut drum_seed = stream(3);
        let quarter = 60. / m.bpm;
        let figure = if self.lines.write {
            self.lines.other.at(s)
        } else {
            self.support
                .filter(|_| self.sequence.reply.target == s)
                .map(|mut group| {
                    // Same pressure curve and articulation as the primary
                    // hand, with no fresh accent on a deck handoff.
                    let fade = 1. - 0.49 * self.arrival_softness() - 0.22 * self.bass_damping();
                    for note in group.notes.iter_mut().flatten() {
                        note.level *= fade * (0.79 + 0.21 * primary.moment.pressure);
                        note.velocity *= 0.84;
                        note.colour *= 0.76;
                    }
                    group
                })
        };
        ClubStep {
            light: contour.light,
            timing: self.timing(s, m, clock),
            figure,
            kit,
            sweep,
            drum_seed: drum_seed.next(),
            colour: stream(1),
            beats: self.accents(s, lower, m, stream(4)),
            bass: self
                .low(s, lower, m, quarter, stream(2))
                .map(|note| lower.bass(note)),
            comping: if self.colour.at == 1 << s {
                self.colour.fingers
            } else {
                [None; 4]
            },
            bow: if self.lines.write && self.lines.bow.at == 1 << s {
                self.lines.bow.notes
            } else {
                [None; 2]
            },
            keys: self.manual.at(s).map(|hand| {
                if self.lines.write {
                    hand
                } else {
                    self.touch(s, primary, hand)
                }
            }),
        }
    }
    fn high(
        &self,
        s: u8,
        tr: Track,
        m: Mix,
        quarter: f32,
        mut hands: Random,
        planned: Option<crate::trace::Rank>,
    ) -> Option<Keyboard> {
        if let Some(group) = self.refrain.play(tr, self.chord, s, quarter, self.swing) {
            return Some(group);
        }
        let phrase = Part::keys(tr, self.form, self.sequence.harmony, s, self.accent);
        let time = phrase.play(s, quarter, self.swing);
        if let Some((style, pitch, rank)) =
            self.form.reply(s, tr.style, self.chord, tr.subject.sung[0])
        {
            let turn = self.form.response.is_some_and(|r| r.turn.is_some());
            if !turn
                && style == Style::House
                && let Some(source) = self.form.response.and_then(|r| self.manual.at(r.source))
                && source.notes.iter().flatten().count() > 1
            {
                // Lift the fingers together and strike the same inversion
                // with less velocity. This is a performed chord, not a
                // louder echo from a separate synth.
                let mut notes = source.notes;
                notes.reverse();
                for note in notes.iter_mut().flatten() {
                    note.mark = time.note;
                    note.seconds = time.seconds;
                    note.level *= 0.76;
                    note.velocity *= 0.73;
                    note.colour *= 0.69;
                }
                return Some(Keyboard {
                    notes,
                    patch: source.patch,
                    from: 0,
                    ranks: Default::default(),
                });
            }
            return Some(
                Keyboard::single(
                    tr.keyboard(),
                    Strike {
                        mark: time.note,
                        pitch,
                        level: phrase.weight
                            * if style == Style::Dub {
                                if turn { 0.013 } else { 0.009 }
                            } else if turn {
                                0.017
                            } else if style == Style::Minimal {
                                0.014
                            } else {
                                0.013
                            },
                        velocity: if turn { 0.62 } else { 0.41 },
                        seconds: time.seconds,
                        colour: 0.19 + tr.shape * 0.14,
                        pan: if style == Style::Minimal {
                            tr.solo_pan()
                        } else {
                            0.41 - tr.sway
                        },
                    },
                )
                .with_choice(rank),
            );
        }
        if tr.keys & (1 << s) == 0 {
            return None;
        }
        let gain = phrase.weight
            * self.form.strength
            * (0.87 + 0.20 * m.energy)
            * (0.94 + 0.11 * hands.unit());
        let mut open =
            (0.20 + 0.55 * tr.shape + 0.43 * (m.light - 0.5) + 0.12 * tr.grit + self.form.filter)
                .clamp(0.05, 1.);
        if tr.style == Style::Dub {
            // One gesture across four bars: the front edge of the chord
            // opens and the final reply recedes.
            let phrase = tr.age % 4;
            let motion = [0.04, 0.13, 0.25, 0.09][phrase as usize];
            open = (open * (0.68 + 0.29 * (tr.age as f32 * 0.66).sin())
                + motion
                + 0.32 * (1. - s as f32 / 16.))
                .min(1.);
        }
        if tr.style == Style::Minimal {
            let (pitch, vel, rank) = tr.cell(s, self.chord, planned);
            // The melody keeps one seat through a sung gesture.
            let pan = tr.solo_pan();
            let (emphasis, shade) = tr.inflect(s);
            Some(
                Keyboard::single(
                    tr.keyboard(),
                    Strike {
                        mark: time.note,
                        pitch,
                        level: [0.031, 0.024, 0.030, 0.026][tr.voice] * gain * vel * emphasis,
                        velocity: (vel * emphasis).min(1.),
                        seconds: time.seconds,
                        colour: (open * vel + shade).clamp(0.08, 1.),
                        pan,
                    },
                )
                .with_choice(rank),
            )
        } else {
            let leader = tr.written & ((1 << s) - 1) == 0;
            if tr.style == Style::House {
                open = tr.house_feel().chord_colour(open, leader);
            }
            let emphasis = if leader || matches!(time.note.art, crate::rhythm::Art::Sync) {
                1.
            } else if s >= 13 {
                0.58
            } else {
                0.79
            };
            let level = match tr.style {
                Style::Dub => [0.063, 0.036, 0.033, 0.037][tr.voice],
                Style::Deep => 0.030,
                Style::House => 0.031,
                Style::Minimal => unreachable!(),
            };
            let (mut tones, rank) = tr.answer(s, self.chord, self.notes, planned);
            if tr.style == Style::Deep && self.next.is_none() && self.refrain.single_pickup() {
                // Keep a solo pickup and its continuation in the same hand.
                // Only a supporting finger can join the upper line later.
                tones[0] = None;
                if tr.line() == super::arrangement::Line::Hold || tr.moment.at < 8 {
                    tones[1] = None;
                }
            }
            // Releasing the lower fingers should not make the top of a
            // chord jump forward. The inside voice carries its warmth.
            let notes = std::array::from_fn(|i| {
                let pitch = tones[i]?;
                let voice = [0.79, 0.83, 0.81][i] * (0.94 + 0.12 * hands.unit());
                let pan = [-0.42, 0.36, -0.07][i] + tr.sway * 0.37;
                Some(Strike {
                    mark: time.note,
                    pitch,
                    level: level * gain * emphasis * voice,
                    velocity: emphasis * (0.92 + 0.11 * hands.unit()),
                    seconds: time.seconds * (0.957 + 0.043 * hands.unit()),
                    colour: open * emphasis,
                    pan,
                })
            });
            Some(Keyboard {
                from: 0,
                patch: tr.keyboard(),
                notes,
                ranks: [rank, Default::default()],
            })
        }
    }
}
