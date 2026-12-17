//! Independent string, keyboard and mallet voices coupled to body resonances.
use crate::synth::{Colour, Frame, Note, Random, Wave, decay};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub struct Touch {
    pub strike: f32,
    pub metal: f32,
    pub sustain: f32,
}

// Damped rotations avoid subtracting two nearly equal numbers at high rates.
#[derive(Clone, Copy, Default)]
pub(crate) struct Mode {
    x: f32,
    y: f32,
    cos: f32,
    sin: f32,
}
impl Mode {
    pub(crate) fn new(hz: f32, tau: f32, gain: f32, rate: f32) -> Self {
        let (s, c) = (TAU * hz / rate).sin_cos();
        let r = decay(tau, rate);
        Self {
            x: gain,
            y: 0.,
            sin: s * r,
            cos: c * r,
        }
    }
    pub(crate) fn phased(mut self, phase: f32) -> Self {
        let (s, c) = phase.sin_cos();
        self.y = self.x * s;
        self.x *= c;
        self
    }
    #[inline(always)]
    pub(crate) fn step(&mut self, input: f32) -> f32 {
        let x = self.x + input;
        self.x = x * self.cos - self.y * self.sin;
        self.y = x * self.sin + self.y * self.cos;
        self.y
    }
}

mod bass;
#[cfg(test)]
mod mallet;
#[cfg(test)]
use mallet::Mallet;
pub(crate) mod resonance;
use resonance::Resonance;
mod keys;
mod reed;
pub(crate) use keys::Hammer;
use reed::Harmonium;

mod contact;
mod guide;
pub(crate) use guide::Guide;
mod hand;
use contact::Contact;

pub struct Acoustic {
    resonance: Box<[Resonance]>,
    contacts: [(Contact, u8); 12],
    interaction: [Random; 4],
    guitar: hand::Hand,
    bass: bass::Bass,
    clock: u64,

    keys: [Hammer; 18],
    reeds: [Harmonium; 4],
    back: f32,

    #[cfg(test)]
    bars: [Mallet; 14],
    body: [Mode; 13],
    board: [Mode; 12],
    feed: [f32; 12],
    coupling: [f32; 13],
}
impl Acoustic {
    pub fn new(w: &Wave, seed: u32, capacity: usize) -> Self {
        let modes = [
            (108., 0.082),
            (178., 0.043),
            (286., 0.046),
            (483., 0.028),
            (674., 0.022),
            (819., 0.014),
            (929., 0.018),
            (1146., 0.013),
            (1345., 0.010),
            (1594., 0.011),
            (1825., 0.008),
            (2134., 0.009),
            (2740., 0.005),
        ];
        Self {
            resonance: std::iter::repeat_with(|| Resonance::new(w.rate))
                .take(capacity)
                .collect(),
            contacts: Default::default(),
            interaction: std::array::from_fn(|slot| Random::at(seed, 0x713491, slot as u32)),
            guitar: hand::Hand::new(seed),
            bass: Default::default(),
            clock: 0,
            board: [
                97., 141., 192., 252., 327., 421., 574., 769., 1013., 1468., 2113., 3208.,
            ]
            .map(|f| Mode::new(f, 0.012 + 6.5 / f, 0., w.rate)),
            feed: [
                97., 141., 192., 252., 327., 421., 574., 769., 1013., 1468., 2113., 3208.,
            ]
            .map(|f| 0.82 / (w.rate * (0.012 + 6.5 / f))),
            keys: Default::default(),
            reeds: Default::default(),
            back: 0.,

            #[cfg(test)]
            bars: Default::default(),
            body: modes.map(|(hz, tau)| Mode::new(hz, tau, 0., w.rate)),
            coupling: modes.map(|(f, tau)| (0.51 + (f / 560.).min(1.12)) / (w.rate * tau)),
        }
    }
    pub fn lift_pedal(&mut self, w: &Wave) {
        self.bass.retain(0, decay(0.18, w.rate));
    }
    pub fn retain(&mut self, mask: u16, fade: f32) {
        self.bass.retain(mask, fade);
        for v in &mut self.reeds {
            v.damper.retain(mask, fade);
        }
        for v in &mut self.resonance {
            v.damper.retain(mask, fade);
        }
        #[cfg(test)]
        for v in &mut self.bars {
            v.damper.retain(mask, fade);
        }
        for v in &mut self.keys {
            v.damper.retain(mask, fade);
        }
    }
    pub fn make_room(&mut self, onset: crate::release::Onset, rate: f32) -> u32 {
        let mut n = 0;
        for v in self.resonance.iter_mut().filter(|v| v.active) {
            if let Some(tau) = onset.against(v.midi) {
                n += v.lift(onset.delay, tau, rate);
            }
        }
        for v in self.keys.iter_mut().filter(|v| v.left > 0) {
            n += v.damper.yield_to(onset, rate);
        }
        for v in self.reeds.iter_mut().filter(|v| v.active) {
            n += v.damper.yield_to(onset, rate);
        }
        #[cfg(test)]
        for v in self.bars.iter_mut().filter(|v| v.left > 0) {
            n += v.damper.yield_to(onset, rate);
        }
        n
    }
    fn contact(&mut self, n: &Note, w: &Wave, t: Touch) {
        // A long written rise softens the hammer, but cannot remove
        // the action from a piano. Keep independent contact sequences
        // so that an answer never changes the next plucked attack.
        if n.rise > 0.08 && !matches!(n.colour, Colour::Grand | Colour::Piano) {
            return;
        }
        let slot = match n.colour {
            Colour::String => 0,
            #[cfg(test)]
            Colour::Wood => 1,
            Colour::Harp => 1,
            Colour::Tine | Colour::Piano | Colour::Grand => 2,
            Colour::Bass if n.rise < 0.1 => 3,
            _ => return,
        };
        if let Some(v) = self.contacts.iter_mut().find(|x| x.0.count == 0) {
            v.0.play(n, w, t, &mut self.interaction[slot as usize], false);
            v.1 = slot;
        }
    }
    pub fn play(
        &mut self,
        n: &Note,
        w: &Wave,
        t: Touch,
        r: &mut Random,
        tone: crate::timbre::Colour,
    ) -> bool {
        let pluck =
            matches!(n.colour, Colour::String).then(|| self.guitar.choose(n, self.clock, w.rate));
        let mut t = t;
        if let Some(hand) = pluck {
            t.strike = (t.strike + hand.edge * 1.67).clamp(0., 1.);
        }
        match n.colour {
            Colour::Bass => {
                if !self.bass.play(n, w, t, r) {
                    return false;
                }
            }
            Colour::Piano | Colour::Grand | Colour::String | Colour::Harp => {
                let channel = match n.colour {
                    Colour::Piano | Colour::Grand => 2,
                    Colour::Harp => 1,
                    _ => 0,
                };
                for v in self.resonance.iter_mut().filter(|v| {
                    v.active
                        && v.channel == channel
                        && (v.midi == n.midi || pluck.is_some_and(|x| x.lane == v.lane))
                }) {
                    v.lift(n.delay, if pluck.is_some() { 0.026 } else { 0.048 }, w.rate);
                }
                if let Some(v) = self.resonance.iter_mut().find(|v| !v.active) {
                    v.excite(n, w, t, r, pluck, tone);
                } else {
                    return false;
                }
            }
            Colour::Harmonium => {
                // One key, plus the releases from previous notes.
                for v in self.reeds.iter_mut().filter(|v| v.active) {
                    v.damper.schedule(n.delay, 0.095, w.rate);
                }
                if let Some(v) = self.reeds.iter_mut().find(|v| !v.active) {
                    *v = Harmonium::start(n, w, t, r);
                } else {
                    return false;
                }
            }
            Colour::Tine => {
                for v in self
                    .keys
                    .iter_mut()
                    .filter(|v| v.left > 0 && v.midi == n.midi)
                {
                    v.damper.schedule(n.delay, 0.055, w.rate);
                }
                if let Some(v) = self.keys.iter_mut().find(|v| v.left == 0) {
                    v.excite(n, w, t, r);
                } else {
                    return false;
                }
            }
            #[cfg(test)]
            Colour::Wood => {
                if let Some(v) = self.bars.iter_mut().find(|v| v.left == 0) {
                    v.excite(n, w, t, r);
                } else {
                    return false;
                }
            }
            _ => unreachable!(),
        }
        self.contact(n, w, t);
        true
    }
    #[inline]
    pub fn tick(&mut self) -> (Frame, Frame, Frame, Frame) {
        self.clock += 1;
        let mut bass = self.bass.tick();
        let mut keys = [0.; 2];
        for v in &mut self.reeds {
            if v.active {
                v.sample(&mut keys);
            }
        }
        for v in &mut self.keys {
            if v.left > 0 {
                v.sample(&mut keys);
            }
        }

        let mut string = [0.; 2];
        let mut bell = [0.; 2];
        #[cfg(test)]
        for b in &mut self.bars {
            if b.left > 0 {
                b.sample(&mut bell);
            }
        }
        for v in &mut self.resonance {
            if v.active {
                v.tick(
                    self.back,
                    match v.channel {
                        0 => &mut string,
                        1 => &mut bell,
                        _ => &mut keys,
                    },
                );
            }
        }
        let force = 0.5 * (string[0] + string[1]);
        for (i, m) in self.body.iter_mut().enumerate() {
            let x = m.step(force * self.coupling[i]);
            string[i % 2] += x;
            string[(i + 1) % 2] += x * 0.66;
        }
        let drive = (keys[0] + keys[1]) * 0.5;
        for (i, mode) in self.board.iter_mut().enumerate() {
            let radiated = mode.step(drive * self.feed[i]);
            keys[i % 2] += radiated;
            keys[(i + 1) % 2] += radiated * 0.42;
        }
        self.back = 0.5 * (keys[0] + keys[1]);
        for (event, part) in &mut self.contacts {
            if event.count > 0 {
                let target = match *part {
                    0 => &mut string,
                    1 => &mut bell,
                    2 => &mut keys,
                    _ => &mut bass,
                };
                event.tick(target);
            }
        }
        (string, bell, keys, bass)
    }
}

#[test]
fn a_slow_key_has_a_hammer_without_changing_the_next_guitar_attack() {
    let wave = Wave::new(48000.);
    let mut pair = [0, 1].map(|_| Acoustic::new(&wave, 782357, 3));
    let mut note = Note {
        gate: None,
        midi: 58,
        velocity: 0.31,
        colour: Colour::Piano,
        gain: 0.02,
        pan: 0.,
        rise: 0.52,
        fall: 2.3,
        tone: 0.29,
        delay: 0.024,
    };
    pair[0].contact(&note, &wave, Touch::default());
    assert!(pair[0].contacts[0].0.count > 0);
    note.colour = Colour::String;
    note.rise = 0.045;
    for a in &mut pair {
        a.contact(&note, &wave, Touch::default());
    }
    let mut energy = [0.; 2];
    for i in 0..4800 {
        let (pluck, _, key, _) = pair[0].tick();
        assert_eq!(pluck, pair[1].tick().0);
        if i < 700 {
            assert_eq!(key, [0.; 2]);
        }
        energy[0] += key[0].powi(2);
        energy[1] += pluck[0].powi(2);
    }
    assert!(energy.iter().all(|x| *x > 0.));
}
