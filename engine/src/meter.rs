//! Read-only signal taps and attacks from the performed score. No audio
//! samples or forecasts leave the worklet for the visualisation.
use crate::stage::{COUNT, Part, Tracks};
use crate::synth::Frame;
use crate::trace::Slot;

#[derive(Default, Clone, Copy)]
struct Contact {
    pitch: f32,
    bus: usize,
    wait: f32,
}

pub struct Meter {
    pub enabled: bool,
    count: u32,
    impulse: f32,
    voice: f32,
    air: f32,
    side: f32,
    returns: Frame,
    energy: [f32; COUNT],
    pending: [Contact; 32],
    used: usize,
    values: [f32; 48],
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            enabled: false,
            count: 0,
            impulse: 0.,
            voice: 0.,
            air: 0.,
            side: 0.,
            returns: [0.; 2],
            energy: [0.; COUNT],
            pending: [Contact::default(); 32],
            used: 0,
            values: [0.; 48],
        }
    }
}

impl Meter {
    // Actual interpolated instrument settings at the end of this block.
    // A requested score can still be waiting for its first downbeat.
    pub fn scene(&mut self, mix: crate::score::Mix, bow: crate::timbre::Colour, chord: [f32; 3]) {
        self.values[35..39].copy_from_slice(&[mix.still, mix.sleep, mix.pulse, mix.neon]);
        self.values[41..45].copy_from_slice(&[bow.point, bow.brightness, bow.ring, mix.settled]);
        self.values[45..].copy_from_slice(&chord);
    }

    pub fn read_material(&mut self, score: &crate::score::Score, bar: &Slot, step: f32) {
        if step == 0. || self.values[22] == 0. {
            let [a, b] = score.materials(bar);
            self.values[20..25].copy_from_slice(&a.0);
            self.values[25..30].copy_from_slice(&b.0);
            self.values[30] = bar.h.mode;
        }
    }

    pub fn performed(&mut self, slot: &Slot, rate: f32) {
        // Keep the current tempo and arrangement between metering windows.
        // The attack queue is separate from the written material above.
        let h = &slot.h;
        self.values[12..18].copy_from_slice(&[
            h.pressure,
            h.style,
            h.ground_low,
            h.next_style,
            h.cross,
            h.bpm,
        ]);
        // Notes can be delayed past a grid crossing. Keep two full
        // simultaneous attacks plus room for staggered bow entrances.
        for n in &slot.notes[..slot.h.events as usize] {
            if n.note > 0. && n.level > 0. && self.used < self.pending.len() {
                self.pending[self.used] = Contact {
                    pitch: n.note,
                    bus: n.bus as usize,
                    // The contact can start partway through this metering window.
                    wait: n.delay + self.count as f32 * 8. / rate,
                };
                self.used += 1;
            }
        }
    }

    #[inline]
    pub fn push(&mut self, parts: &Tracks, kick: f32, contact: Frame) {
        self.count += 1;
        self.impulse = self.impulse.max(kick);
        let mut high = [0.; 2];
        for (i, &[l, r]) in parts.iter().enumerate() {
            self.energy[i] += l * l + r * r;
            if i >= Part::Pluck as usize {
                high[0] += l;
                high[1] += r;
            }
        }
        let a = high[0] * high[0];
        let b = high[1] * high[1];
        self.voice += a + b;
        self.side += b - a;
        self.air += contact[0] * contact[0] + contact[1] * contact[1];
    }

    #[inline]
    pub fn reflected(&mut self, frame: Frame) {
        for (sum, x) in self.returns.iter_mut().zip(frame) {
            *sum += x * x;
        }
    }

    pub fn finish(&mut self, rate: f32) -> *const f32 {
        let scale = 0.5 / self.count.max(1) as f32;
        let level = |part: Part| (self.energy[part as usize] * scale).sqrt();
        let mut pitch = 0_f32;
        let mut notes = 0u16;
        let mut registers = 0u16;
        let mut tones = 0u16;
        let mut bass = 0_f32;
        // Lowest and highest sounding attacks in each of the four groups
        // metered below. Keep the same delay and audibility gate as tones.
        let mut ranges = [[0u16; 2]; 4];
        let mut keep = 0;
        for i in 0..self.used {
            let mut n = self.pending[i];
            n.wait -= self.count as f32 * 8. / rate;
            if n.wait > 0. {
                self.pending[keep] = n;
                keep += 1;
            } else if self.energy[n.bus] * scale > 1e-13 {
                pitch = pitch.max(n.pitch);
                notes |= 1 << (n.pitch as u16 % 12);
                // One bit per minor third from C2 to B5. Keep octave
                // spacing even when two voices play the same degree.
                // Drums and bass have their own continuous controls.
                if n.bus == Part::Bass as usize {
                    bass = n.pitch;
                } else if n.bus >= Part::Pluck as usize {
                    tones |= 1 << (n.pitch as u16 % 12);
                    let band = ((n.pitch as u16).saturating_sub(36) / 3).min(15);
                    registers |= 1 << band;
                    let group = match n.bus {
                        b if b == Part::Pluck as usize => 0,
                        b if b == Part::Keys as usize => 1,
                        b if b == Part::Bow as usize => 2,
                        b if b == Part::Wood as usize || b == Part::Wind as usize => 3,
                        _ => continue,
                    };
                    let [low, high] = &mut ranges[group];
                    let key = n.pitch as u16;
                    if *low == 0 || key < *low {
                        *low = key;
                    }
                    *high = key.max(*high);
                }
            }
        }
        self.used = keep;
        // Preserve the actual chord members and the separate bass line.
        // An empty window has no new attacks even under a sustained chord.
        self.values[18] = tones as f32;
        self.values[19] = bass;
        for (value, [low, high]) in self.values[31..35].iter_mut().zip(ranges) {
            *value = (low | high << 7) as f32;
        }
        self.values[..12].copy_from_slice(&[
            self.impulse,
            level(Part::Bass),
            (self.voice * scale).sqrt(),
            (self.air * scale).sqrt(),
            self.side / (self.voice + 0.000001),
            level(Part::Pluck),
            level(Part::Keys),
            level(Part::Bow),
            level(Part::Wind).hypot(level(Part::Wood)),
            pitch,
            notes.count_ones() as f32,
            registers as f32,
        ]);
        self.count = 0;
        self.impulse = 0.;
        self.voice = 0.;
        self.air = 0.;
        self.side = 0.;
        self.values[39] = (2. * scale * self.returns[0]).sqrt();
        self.values[40] = (2. * scale * self.returns[1]).sqrt();
        self.returns = [0.; 2];
        self.energy.fill(0.);
        self.values.as_ptr()
    }
}

#[test]
fn a_late_contact_waits_for_its_own_frame_and_a_muted_lane_has_no_note() {
    let mut meter = Meter::default();
    let mut step = Slot::default();
    let mut tracks = Tracks::default();
    tracks[Part::Keys as usize] = [0.2, -0.1];
    for _ in 0..72 {
        meter.push(&tracks, 0., [0.; 2]);
    }
    for (pitch, bus) in [(60, Part::Keys), (72, Part::Keys), (67, Part::Pluck)] {
        step.push(crate::trace::Event {
            note: pitch as f32,
            level: 0.1,
            delay: 0.009,
            bus: bus as u8 as f32,
            ..Default::default()
        });
    }
    meter.performed(&step, 48000.);
    for _ in 0..24 {
        meter.push(&tracks, 0., [0.; 2]);
    }
    meter.finish(48000.);
    assert_eq!(meter.values[9..11], [0., 0.]);
    assert_eq!(meter.values[11], 0.);
    assert_eq!(meter.values[31..35], [0.; 4]);
    for _ in 0..96 {
        meter.push(&tracks, 0., [0.; 2]);
    }
    meter.finish(48000.);
    // Octaves light one degree. The muted pluck cannot add a second.
    assert_eq!(meter.values[9..11], [72., 1.]);
    assert_eq!(meter.values[11], ((1 << 8) | (1 << 12)) as f32);
    assert_eq!(meter.values[18..20], [1., 0.]);
    assert_eq!(meter.values[31..35], [0., (60 | 72 << 7) as f32, 0., 0.]);
    meter.finish(48000.);
    assert_eq!(meter.values[9..11], [0., 0.]);
    assert_eq!(meter.values[11], 0.);
    assert_eq!(meter.values[18..20], [0., 0.]);
    assert_eq!(meter.values[31..35], [0.; 4]);
}

#[test]
fn register_follows_the_performing_instrument() {
    let mut meter = Meter::default();
    let mut step = Slot::default();
    let mut tracks = Tracks::default();
    for (note, bus) in [
        (48., Part::Keys),
        (60., Part::Pluck),
        (67., Part::Wind),
        (50., Part::Wood),
        (72., Part::Bow),
        (55., Part::Keys),
    ] {
        tracks[bus as usize] = [0.2, 0.2];
        step.push(crate::trace::Event {
            note,
            level: 0.1,
            bus: bus as u8 as f32,
            ..Default::default()
        });
    }
    meter.performed(&step, 48000.);
    meter.push(&tracks, 0., [0.; 2]);
    meter.finish(48000.);
    let range = |lo: u16, hi: u16| f32::from(lo | hi << 7);
    assert_eq!(
        meter.values[31..35],
        [range(60, 60), range(48, 55), range(72, 72), range(50, 67)]
    );
}

#[test]
fn the_bass_and_chord_can_have_different_pitches_at_the_same_attack() {
    let mut meter = Meter::default();
    let mut step = Slot::default();
    let mut tracks = Tracks::default();
    for (note, bus) in [(36., Part::Bass), (63., Part::Keys), (67., Part::Keys)] {
        tracks[bus as usize] = [0.2, 0.2];
        step.push(crate::trace::Event {
            note,
            level: 0.2,
            bus: bus as u8 as f32,
            ..Default::default()
        });
    }
    meter.performed(&step, 48000.);
    meter.push(&tracks, 0., [0.; 2]);
    meter.finish(48000.);
    assert_eq!(meter.values[18..20], [((1 << 3) | (1 << 7)) as f32, 36.]);
    meter.push(&tracks, 0., [0.; 2]);
    meter.finish(48000.);
    assert_eq!(meter.values[18..20], [0., 0.]);
}
