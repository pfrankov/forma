//! Unmetered song outside the musical clock. One distant call at a time,
//! with a contour, a pulse envelope and pauses at two different scales.
use crate::synth::{Frame, Random, Wave};

#[derive(Clone, Copy)]
struct Syllable {
    hz: [f32; 4],
    ms: f32,
    rest: f32,
    weight: f32,
    turns: f32,
}

const fn sound(hz: [f32; 4], ms: f32, rest: f32, weight: f32, turns: f32) -> Syllable {
    Syllable {
        hz,
        ms,
        rest,
        weight,
        turns,
    }
}

// Individual call gestures. The singer varies register, length and the
// number of returns within a phrase. Curves never follow the music's key.
const RISE: Syllable = sound([1480., 2080., 1300., 3030.], 178., 95., 0.93, 0.);
const DIP: Syllable = sound([3150., 1540., 1850., 2790.], 124., 49., 0.78, 0.);
const TAIL: Syllable = sound([2610., 2900., 1700., 1280.], 124., 219., 0.64, 0.);
const CURL: Syllable = sound([1780., 3020., 2160., 1870.], 192., 44., 1., 0.);
const TOP: Syllable = sound([2410., 2680., 3250., 2240.], 82., 63., 0.7, 0.);
const SHAKE: Syllable = sound([2620., 1730., 2790., 1420.], 242., 207., 0.58, 5.2);
const STEP: Syllable = sound([2160., 2720., 2710., 3060.], 108., 108., 0.72, 0.);
const FLICK: Syllable = sound([2960., 3160., 1550., 1420.], 71., 40., 0.63, 0.);
const REED: Syllable = sound([3840., 3530., 3650., 3420.], 22., 18., 0.65, 0.);
const FORMS: [&[Syllable]; 6] = [
    &[CURL, TOP, TAIL],
    &[RISE, DIP, SHAKE, TOP, TAIL],
    &[STEP, STEP, CURL, FLICK],
    &[CURL, TOP, TOP, SHAKE],
    &[TOP, FLICK, FLICK, DIP],
    &[DIP, TAIL, RISE],
];

// Allow the entire selected call, including its internal rests and
// timing jitter, to finish before the next lead attack. A following call
// of the same bout must find its own window in the written score.
fn window(song: &[Syllable], pace: f32) -> f32 {
    let mut ms = 0.;
    for (i, syllable) in song.iter().enumerate() {
        ms += syllable.ms * 1.06;
        if i + 1 < song.len() {
            ms += syllable.rest * 1.12;
        }
    }
    ms * pace * 0.001 + 0.17
}

struct Song {
    form: usize,
    index: usize,
    count: usize,
    pitch: f32,
    pace: f32,
    level: f32,
    direction: f32,
    rounds: u8,
}

pub(super) struct Calls {
    insect: bool,
    rng: Random,
    breath: Random,
    song: Song,
    phase: u32,
    noise: f32,
    next: u32,
    current: Syllable,
    length: u32,
    remaining: u32,
    last: usize,
    gate: f32,
    // A short interaural delay locks a call to one side of the scene.
    tap: [f32; 128],
    cursor: usize,
    delay: usize,
    levels: Frame,
}

impl Calls {
    pub(super) fn new(rate: f32, seed: u32, insect: bool) -> Self {
        let mut rng = Random::at(seed, 72, if insect { 881 } else { 882 });
        Self {
            insect,
            next: (rate * (if insect { 1.2 } else { 1.8 } + rng.unit() * 2.65)) as u32,
            rng,
            breath: Random::at(seed, 135, if insect { 971 } else { 972 }),
            phase: 0,
            noise: 0.,
            song: Song {
                form: 0,
                index: 0,
                count: 0,
                pitch: 1.,
                pace: 1.,
                level: 0.,
                direction: 0.,
                rounds: 0,
            },
            current: RISE,
            remaining: 0,
            length: 0,
            last: usize::MAX,
            gate: 0.,
            tap: [0.; 128],
            cursor: 0,
            delay: 0,
            levels: [0.; 2],
        }
    }
    fn begin(&mut self, rate: f32, busy: bool, presence: f32, gap: f32) {
        let rng = &mut self.rng;
        let s = &mut self.song;
        if s.index == 0 || s.index == s.count {
            let choose = s.index == s.count;
            if presence < 0.045 || busy || (choose && s.rounds == 0 && rng.unit() > presence.sqrt())
            {
                self.next = (rate * (0.34 + (0.67 + 6.5 * (1. - presence)) * rng.unit())) as u32;
                return;
            }
        }
        if s.index == s.count {
            if s.rounds == 0 {
                let mut choice = rng.next() as usize % FORMS.len();
                if choice == self.last {
                    choice = (choice + 1) % FORMS.len()
                }
                self.last = choice;
                s.form = choice;
                s.pitch = if self.insect {
                    0.89 + 0.19 * rng.unit()
                } else {
                    0.85 + 0.34 * rng.unit()
                };
                s.pace = 0.84 + 0.34 * rng.unit();
                s.level = if self.insect { 0.00072 } else { 0.00139 } * (0.60 + 0.40 * rng.unit());
                s.direction = (0.19 + 0.64 * rng.unit()) * rng.signed().signum();
                s.rounds = if self.insect {
                    2 + (rng.next() % 5) as u8
                } else {
                    u8::from(rng.unit() < 0.39)
                };
            } else {
                s.rounds -= 1;
                s.pitch *= 1. + rng.signed() * 0.022;
                s.level *= 0.88 + 0.14 * rng.unit();
            }
            s.index = 0;
            s.count = if self.insect {
                3 + (rng.next() % 3) as usize
            } else {
                FORMS[s.form].len()
            };
        }
        if s.index == 0 {
            let span = if self.insect {
                window(&[REED; 5][..s.count], s.pace)
            } else {
                window(FORMS[s.form], s.pace)
            };
            if span > gap {
                // Leave this call pending, without occupying the stage.
                // Retry off-grid. A rest never re-rolls pitch or contour.
                self.next = (rate * (0.31 + 0.48 * rng.unit())) as u32;
                return;
            }
        }
        let mut spec = if self.insect {
            REED
        } else {
            FORMS[s.form][s.index]
        };
        let scaling = s.pitch * (1. + rng.signed() * 0.012);
        spec.hz = spec.hz.map(|v| v * scaling);
        let pan = s.direction;
        self.levels = [1. - 0.52 * pan, 1. + 0.52 * pan];
        self.delay = (0.00059 * rate * pan.abs()).round().min(127.) as usize;
        self.length = (spec.ms * 0.001 * rate * s.pace * (1. + 0.06 * rng.signed())) as u32;
        self.remaining = self.length;
        self.gate = spec.weight * s.level * (0.86 + 0.14 * rng.unit());
        self.current = spec;
        s.index += 1;
        let gap = if s.index < s.count {
            spec.rest * 0.001 * s.pace * (1. + 0.12 * rng.signed())
        } else if s.rounds > 0 {
            if self.insect {
                0.17 + 0.20 * rng.unit()
            } else {
                0.78 + 1.48 * rng.unit()
            }
        } else if self.insect {
            4.8 + 12. * rng.unit() + 11. * (1. - presence)
        } else {
            6.4 + 14. * rng.unit() + 20. * (1. - presence)
        };
        self.next = (rate * gap) as u32;
    }
    pub(super) fn phrase(&self) -> bool {
        self.sounding() || self.song.index > 0 && self.song.index < self.song.count
    }
    pub(super) fn sounding(&self) -> bool {
        self.remaining > 0
    }
    #[inline]
    pub(super) fn sample(
        &mut self,
        w: &Wave,
        busy: bool,
        presence: f32,
        gap: f32,
        out: &mut Frame,
    ) {
        if self.remaining == 0 {
            if self.next > 0 {
                self.next -= 1;
                return;
            }
            self.begin(w.rate, busy, presence, gap);
            if self.remaining == 0 {
                return;
            }
        }
        let spec = self.current;
        let t = 1. - self.remaining as f32 / self.length as f32;
        let v = 1. - t;
        let [a, b, c, d] = spec.hz;
        let trill = if spec.turns == 0. {
            0.
        } else {
            w.sin(((spec.turns * t).fract() * 4294967296.) as u32)
        };
        self.noise += 0.075 * (self.breath.signed() - self.noise);
        let hz = (a * v * v * v + 3. * b * v * v * t + 3. * c * v * t * t + d * t * t * t)
            * (1. + 0.004 * self.noise + 0.074 * trill);
        self.phase = self.phase.wrapping_add(w.delta(hz));
        let x = w.sin(self.phase);
        let second = w.sin(self.phase.wrapping_mul(2));
        let third = w.sin(self.phase.wrapping_mul(3));
        let colour = if self.insect { 0.17 } else { 0.13 + 0.14 * t };
        let edge = (t * 8.).min(1.) * (v * 6.).min(1.);
        let body = if self.insect {
            4. * t * v
        } else {
            5.8 * t * v * v + 0.57 * v * t
        };
        let bend = if spec.turns == 0. {
            1.
        } else {
            0.75 + 0.25 * trill
        };
        let y = self.gate
            * presence
            * edge
            * body
            * bend
            * (x + colour * second + 0.06 * third + 0.043 * self.noise);
        self.tap[self.cursor] = y;
        let past = self.tap[self.cursor.wrapping_sub(self.delay) & 127];
        self.cursor = (self.cursor + 1) & 127;
        let frame = if self.song.direction > 0. {
            [past, y]
        } else {
            [y, past]
        };
        for i in 0..2 {
            out[i] += frame[i] * self.levels[i];
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            self.tap.fill(0.)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_call_waits_for_its_own_duration_and_keeps_its_identity() {
        let rate = 48_000.;
        let w = Wave::new(rate);
        for insect in [true, false] {
            for seed in 1..=32 {
                let mut calls = Calls::new(rate, seed, insect);
                calls.begin(rate, false, 1., 0.);
                assert_eq!(calls.song.index, 0);
                assert!(!calls.phrase());
                let s = &calls.song;
                let planned = (s.form, s.count, s.pitch, s.pace);
                let length = if insect {
                    window(&[REED; 5][..s.count], s.pace)
                } else {
                    window(FORMS[s.form], s.pace)
                };
                calls.begin(rate, false, 1., length - 0.01);
                assert!(!calls.phrase());
                calls.begin(rate, true, 1., length);
                assert!(!calls.phrase());
                calls.begin(rate, false, 1., length);
                assert!(calls.phrase());
                let s = &calls.song;
                assert_eq!(planned, (s.form, s.count, s.pitch, s.pace));
                let mut total = 0;
                let mut rendering = [0.; 2];
                while calls.phrase() {
                    // A running call must never get cut at a syllable boundary.
                    calls.sample(&w, true, 1., 0., &mut rendering);
                    total += 1;
                    assert!(total < (length * rate) as usize);
                }
                assert!(total as f32 / rate <= length - 0.15);
            }
        }
    }
}
