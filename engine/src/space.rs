//! A stereo echo and a modulated eight-path diffuse room.
mod drum;
use crate::stage::{PLAYERS, Sends, Tracks};
use crate::synth::{Frame, pole};

struct Line {
    buffer: Box<[f32]>,
    cursor: usize,
    state: f32,
}
impl Line {
    fn new(rate: f32, seconds: f32) -> Self {
        Self {
            buffer: vec![0.; (seconds * rate) as usize | 1].into_boxed_slice(),
            cursor: 0,
            state: 0.,
        }
    }
    #[inline(always)]
    fn write(&mut self, x: f32) {
        self.buffer[self.cursor] = x;
        self.cursor += 1;
        if self.cursor == self.buffer.len() {
            self.cursor = 0;
        }
    }
}

// Both read heads remain at fixed pitches while a tempo change is faded in.
struct Echo {
    line: Line,
    previous: usize,
    next: usize,
    phase: f32,
    increment: f32,
    unit: f32,
}
impl Echo {
    fn new(rate: f32, tempo: f32, beats: f32) -> Self {
        let unit = beats * 60. * rate;
        let n = (unit / tempo) as usize;
        Self {
            line: Line::new(rate, beats * 2.),
            previous: n,
            next: n,
            phase: 1.,
            increment: 1. / (rate * 0.43),
            unit,
        }
    }
    fn retime(&mut self, bpm: f32) {
        let n = (self.unit / bpm) as usize;
        if self.phase >= 1. && self.next.abs_diff(n) > self.next / 70 {
            self.previous = self.next;
            self.next = n.min(self.line.buffer.len() - 1);
            self.phase = 0.;
        }
    }
    #[inline]
    fn read(&mut self, damp: f32) -> f32 {
        let l = &mut self.line;
        let sample = |offset: usize| {
            l.buffer[if l.cursor >= offset {
                l.cursor - offset
            } else {
                l.cursor + l.buffer.len() - offset
            }]
        };
        let mut x = sample(self.next);
        if self.phase < 1. {
            x = self.phase * x + (1. - self.phase) * sample(self.previous);
            self.phase += self.increment;
        }
        l.state += (x - l.state) * damp;
        l.state
    }
}
// Slowly changing reflection paths prevent a sustained note from locking
// onto a single room resonance. A bounded parabolic LFO determines length.
struct Path {
    delay: Line,
    flight: f32,
    step: f32,
    excursion: f32,
    bass: f32,
    flight_seconds: f32,
    reflect: Frame,
}
impl Path {
    fn new(rate: f32, time: f32, hz: f32, phase: f32) -> Self {
        Self {
            delay: Line::new(rate, time),
            flight: phase,
            step: hz / rate,
            excursion: rate * (0.00036 + 0.00084 * phase),
            flight_seconds: time,
            reflect: [0.; 2],
            bass: 0.,
        }
    }
    #[inline]
    fn read(&mut self) -> f32 {
        let line = &mut self.delay;
        self.flight += self.step;
        if self.flight >= 1. {
            self.flight -= 1.;
        }
        let path = 4. * self.flight * (1. - self.flight) * self.excursion;
        let n = path as usize;
        let mut p = line.cursor + n;
        if p >= line.buffer.len() {
            p -= line.buffer.len();
        }
        let next = if p + 1 == line.buffer.len() { 0 } else { p + 1 };
        let a = line.buffer[p];
        a + (line.buffer[next] - a) * (path - n as f32)
    }
    fn decay(&mut self, body: f32, top: f32) {
        // Amplitude after each round trip. Every path reaches -60 dB
        // in the same elapsed time, despite the unequal path lengths.
        let rate = -3. * std::f32::consts::LN_10 * self.flight_seconds;
        self.reflect = [(rate / body).exp(), (rate / top).exp()];
    }
    #[inline]
    fn scatter(&mut self, drive: f32, returned: f32, low: f32, high: f32) {
        // Absorption happens in the return, after the listener has
        // heard the first arrival. Keep DC out of the long feedback.
        self.bass += low * (returned - self.bass);
        let body = returned - 0.68 * self.bass;
        self.delay.state += high * (body - self.delay.state);
        let [mid, top] = self.reflect;
        self.delay
            .write(drive + top * body + (mid - top) * self.delay.state);
    }
}

struct Hall {
    paths: [Path; 8],
    diffuse: [Line; 6],
    lo: f32,
    hi: f32,
    body_time: f32,
    air_time: f32,
}
impl Hall {
    fn new(rate: f32) -> Self {
        let times = [
            0.0367, 0.0461, 0.0537, 0.0619, 0.0683, 0.0781, 0.0917, 0.1031,
        ];
        let frequencies = [0.157, 0.278, 0.401, 0.193, 0.224, 0.312, 0.116, 0.176];
        Self {
            paths: std::array::from_fn(|i| {
                Path::new(
                    rate,
                    times[i],
                    frequencies[i],
                    ((i * 5 + 2) % 8) as f32 / 8.,
                )
            }),
            diffuse: [0.0033, 0.0057, 0.0089, 0.0103, 0.0169, 0.0223].map(|t| Line::new(rate, t)),
            lo: pole(125., rate),
            hi: pole(2450., rate),
            body_time: 0.,
            air_time: 0.,
        }
    }
    fn update(&mut self, room: f32, electronic: f32, neon: f32, sleep: f32) {
        let body = 0.98 + 2.88 * room + 0.67 * neon + 0.25 * sleep;
        let air = body * (0.72 - 0.16 * electronic + 0.076 * neon - 0.22 * sleep);
        if (self.body_time - body).abs() < 0.006 && (self.air_time - air).abs() < 0.006 {
            return;
        }
        self.body_time = body;
        self.air_time = air;
        for path in &mut self.paths {
            path.decay(body, air);
        }
    }
    #[inline]
    fn process(&mut self, input: Frame) -> Frame {
        let mut y = input;
        for pair in self.diffuse.as_chunks_mut::<2>().0 {
            for (line, x) in pair.iter_mut().zip(y.iter_mut()) {
                let delayed = line.buffer[line.cursor];
                let v = delayed - 0.63 * *x;
                line.write(*x + v * 0.63);
                *x = v;
            }
            y = [
                (y[0] + y[1]) * std::f32::consts::FRAC_1_SQRT_2,
                (y[1] - y[0]) * std::f32::consts::FRAC_1_SQRT_2,
            ];
        }
        let [l, r] = y;
        let paths = self.paths.each_mut().map(Path::read);
        let [a, b, c, d, e, f, g, h] = paths;
        let returns = [
            (a + b - c + d - e + f - g - h) * std::f32::consts::FRAC_1_SQRT_2,
            (-a + b + c + d - e - f - g + h) * std::f32::consts::FRAC_1_SQRT_2,
        ];
        // The orthogonal reflection preserves energy. Every return
        // attenuates it according to the distance travelled.
        let twice_mean = (a + b + c + d + e + f + g + h) * 0.25;
        let drive = [l, r, -r, l, r, -l, -l, -r];
        for ((path, sample), x) in self.paths.iter_mut().zip(paths).zip(drive) {
            path.scatter(0.5 * x, twice_mean - sample, self.lo, self.hi);
        }
        returns.map(|v| v * 0.51)
    }
}

// A signed stereo throw on the actual foreground ostinato. Its return
// fills the interleaved slots. It never creates another score event.
pub struct Repeats {
    taps: [Echo; 2],
    tone: f32,
    live: usize,
}
impl Repeats {
    pub fn new(rate: f32, tempo: f32) -> Self {
        Self {
            taps: std::array::from_fn(|_| Echo::new(rate, tempo, 0.75)),
            tone: pole(2250., rate),
            live: 0,
        }
    }
    pub fn update(&mut self, bpm: f32) {
        for t in &mut self.taps {
            t.retime(bpm);
        }
    }
    pub fn apply(&mut self, frame: &mut Frame, amount: f32) {
        if amount > 0. {
            self.live = self.taps[0].line.buffer.len() * 3;
        } else if self.live == 0 {
            return;
        } else {
            self.live -= 1;
        }
        let [l, r] = self.taps.each_mut().map(|x| x.read(self.tone));
        let source = *frame;
        for (i, echo) in [r, l].into_iter().enumerate() {
            self.taps[i].line.write(amount * source[i] + echo * 0.27);
            frame[i] += echo * [1.17, 0.92][i];
        }
    }
}
pub struct Space {
    pub console: crate::mix::Console,
    audition: f32,
    target: f32,
    increment: f32,
    delay: [Echo; 2],
    reflected: Frame,
    hall: Hall,
    kit: drum::DrumRoom,

    rate: f32,
    electronic: f32,
    neon: f32,
    tape: f32,
    rumble: Frame,
    bass_cut: f32,
    cut: f32,
    master: Output,
    monitor: Output,
    glue: Bus,
    mono: f32,
    low_side: f32,
    scene_energy: Frame,
    average: f32,
    tilt: f32,
    weight: f32,
    hold: usize,
}
impl Space {
    pub fn new(rate: f32, tempo: f32) -> Self {
        Self {
            console: Default::default(),
            audition: 0.,
            target: 0.,
            increment: 1. / (rate * 0.081),
            reflected: [0.; 2],
            delay: [Echo::new(rate, tempo, 0.75), Echo::new(rate, tempo, 0.5)],
            hall: Hall::new(rate),
            kit: drum::DrumRoom::new(rate),
            rate,
            electronic: 0.,
            neon: 0.,
            tape: 0.,
            rumble: [0.; 2],
            bass_cut: pole(175., rate),
            cut: pole(1430., rate),
            master: Output::new(rate),
            monitor: Output::new(rate),
            glue: Bus::new(rate),
            mono: pole(105., rate),
            low_side: 0.,
            scene_energy: [0.000016; 2],
            average: pole(0.035, rate),
            tilt: 0.,
            weight: 0.,
            hold: 0,
        }
    }
    pub fn decay_times(&self) -> [f32; 2] {
        [self.hall.body_time, self.hall.air_time]
    }
    pub fn audition(&self) -> f32 {
        self.audition
    }
    fn dry_share(&self) -> f32 {
        let q = self.audition;
        q * q * (3. - 2. * q)
    }
    // The musical return after feedback filtering and ducking, before
    // the walls and diffuse field. Its input send can already be silent.
    pub fn delay_return(&self) -> Frame {
        let wet = 1. - self.dry_share();
        self.reflected.map(|x| wet * x)
    }
    pub fn listen(&mut self, dry: bool, start: bool) {
        if dry && self.audition == 0. {
            self.monitor.low = [0.; 2];
            self.monitor.sub = [0.; 2];
            self.monitor.peak = 0.;
        }
        self.target = if dry { 1. } else { 0. };
        if start {
            self.audition = self.target;
        }
    }
    #[inline]
    pub fn reference(&mut self, tracks: &Tracks) -> Frame {
        self.audition += (self.target - self.audition).clamp(-self.increment, self.increment);
        if self.audition == 0. {
            return [0.; 2];
        }
        // No perspective EQ, distance, auxiliary returns or grain bus.
        // Fixed per-family trims keep the monitor at a useful level.
        let mut frame = [0.; 2];
        for (track, gain) in tracks[..PLAYERS]
            .iter()
            .zip([1.02, 0.99, 0.95, 1.03, 0.79, 0.71, 0.88])
        {
            frame[0] += track[0] * gain;
            frame[1] += track[1] * gain;
        }
        frame
    }
    pub fn update(&mut self, mix: crate::score::Mix, send: f32) {
        let crate::score::Mix {
            bpm,
            pulse: electronic,
            neon,
            space: room,
            sleep,
            ..
        } = mix;
        self.tape = electronic * ((send - 2.9) * 0.22).clamp(0., 1.);
        self.neon = neon;
        self.electronic = electronic;
        self.mono = pole(104. + electronic * 12., self.rate);
        self.cut = pole(
            1430. + electronic * 2320. + neon * 760. - 1240. * self.tape,
            self.rate,
        );
        self.hall.update(room, electronic, neon, sleep);

        for d in &mut self.delay {
            d.retime(bpm);
        }
    }
    #[inline]
    pub fn process(&mut self, sends: Sends, room: f32, stereo: f32, dark: f32, trim: f32) -> Frame {
        let Sends {
            direct,
            crossed,
            walls,
            kit,
            hall,
            repeat,
            focus,
            reference,
        } = sends;
        let wet = self.electronic;
        let mut echo = self.delay.each_mut().map(|line| line.read(self.cut));
        for (i, sample) in echo.iter_mut().enumerate() {
            self.rumble[i] += self.bass_cut * (*sample - self.rumble[i]);
            *sample -= wet * self.rumble[i];
            *sample /= (1. + wet * 46. * (*sample) * (*sample)).sqrt();
        }
        let [a, b] = echo;
        let feedback = 0.31 + wet * 0.234 + self.neon * 0.19 + self.tape * 0.301;
        self.delay[0].line.write(repeat[1] + feedback * b);
        self.delay[1].line.write(repeat[0] + feedback * a);
        // Reduce the old reflection, independently of the feedback
        // loop. Stopping one hand must not erase the room's memory.
        let echo_level = (0.32 + 0.144 * wet + 0.27 * self.tape) * (1. - focus);
        let [near_l, near_r] = if wet > 0. {
            self.kit.process(kit)
        } else {
            [0.; 2]
        };
        self.reflected = [echo_level * a, echo_level * b];
        let l = walls[0] + self.reflected[0];
        let r = walls[1] + self.reflected[1];
        let [diff_l, diff_r] = self.hall.process([hall[0] + l * 0.54, hall[1] + r * 0.54]);
        // Ease the diffuse field under the near voice, not the return
        // feeding the delay network. Its tail survives the phrase.
        let ambience = 1. - 0.58 * focus;
        let mut mix = [
            direct[0] + crossed[0] + l + wet * near_l + ambience * diff_l,
            direct[1] + crossed[1] + r + wet * near_r + ambience * diff_r,
        ];
        let mid = 0.5 * (mix[0] + mix[1]);
        let delta = mix[0] - mix[1];
        self.low_side += (delta - self.low_side) * self.mono;
        let side = (delta - self.low_side * 0.86)
            * (0.15 + 0.79 * stereo * (1. - 0.32 * self.neon) + 0.034 * wet);
        mix = [mid + side, mid - side];
        // Very slow steering towards centre is confined to spacious
        // scenes, well below the timescale of direct attacks and replies.
        for (power, x) in self.scene_energy.iter_mut().zip(mix) {
            *power += self.average * (x * x - *power);
        }
        if self.hold == 0 {
            let [a, b] = self.scene_energy;
            self.tilt = (0.53 * room * (a - b) / (a + b + 2e-7)).clamp(-0.115, 0.115);
            self.hold = 128;
        }
        self.hold -= 1;
        self.weight += self.average * 1.84 * (self.tilt - self.weight);
        mix[0] *= 1. - self.weight;
        mix[1] *= 1. + self.weight;
        self.console.master(&mut mix);
        if wet > 0. {
            self.glue.process(&mut mix, wet);
        }
        let room_output = self.master.process(mix, dark, trim);
        if self.audition == 0. {
            return room_output;
        }
        let source = self.monitor.process(reference, dark, trim);
        if self.audition == 1. {
            return source;
        }
        let amount = self.dry_share();
        std::array::from_fn(|i| room_output[i] + amount * (source[i] - room_output[i]))
    }
}

// Keep the two output detectors independent. After comparison the scene
// is sample-identical to uninterrupted listening, including its tail.
struct Output {
    low: Frame,
    sub: Frame,
    dc: f32,
    peak: f32,
    attack: f32,
    recover: f32,
}
impl Output {
    fn new(rate: f32) -> Self {
        Self {
            low: [0.; 2],
            sub: [0.; 2],
            dc: pole(18., rate),
            peak: 0.,
            attack: pole(39., rate),
            recover: pole(0.82, rate),
        }
    }
    #[inline]
    fn process(&mut self, mut mix: Frame, dark: f32, trim: f32) -> Frame {
        for (i, y) in mix.iter_mut().enumerate() {
            self.low[i] += (*y - self.low[i]) * dark;
            self.sub[i] += (self.low[i] - self.sub[i]) * self.dc;
            *y = (self.low[i] - self.sub[i]) * 1.47 * trim;
        }
        // One detector on the stereo pair. Only isolated accents enter
        // the soft knee, preserving direction and the phrasing of rests.
        let instant = mix[0].abs().max(mix[1].abs());
        let k = if instant > self.peak {
            self.attack
        } else {
            self.recover
        };
        self.peak += k * (instant - self.peak);
        let over = (self.peak - 0.13).max(0.);
        let gain = 1. / (1. + 1.91 * over);
        mix.map(|v| {
            let x = v * gain;
            x / (1. + x * x).sqrt() * 0.89
        })
    }
}

// A single stereo detector catches the body of a four-to-the-floor beat.
// The room and the delays enter the same gain stage. Only Pulse drives it.
struct Bus {
    detector: f32,
    speed: f32,
    release: f32,
    sat: [crate::dsp::Saturator; 2],
}
impl Bus {
    fn new(rate: f32) -> Self {
        Self {
            detector: 0.,
            speed: pole(17., rate),
            release: pole(1.34, rate),
            sat: [crate::dsp::Saturator::new(21., 0.012); 2],
        }
    }
    #[inline]
    fn process(&mut self, pair: &mut Frame, amount: f32) {
        let instant = 0.5 * (pair[0] * pair[0] + pair[1] * pair[1]);
        self.detector += (instant - self.detector)
            * if instant > self.detector {
                self.speed
            } else {
                self.release
            };
        let above = (self.detector.sqrt() - 0.053).max(0.);
        let gain = 1.37 / (1. + above * 4.6);
        for (value, stage) in pair.iter_mut().zip(&mut self.sat) {
            let shape = stage.run(*value) * gain;
            *value += amount * (shape - *value);
        }
    }
}

#[test]
fn dotted_eighth_echo_crosses_channels_and_expires_without_another_source() {
    for (tempo, rate) in [(115., 48000.), (150., 44100.), (126., 96000.)] {
        let mut taps = Repeats::new(rate, tempo);
        let expected = (45. * rate / tempo) as usize;
        let mut signal = [1., 0.];
        taps.apply(&mut signal, 0.72);
        for i in 1..=(5. * rate) as usize {
            let mut frame = [0.; 2];
            taps.apply(&mut frame, 0.);
            if i < expected {
                assert_eq!(frame, [0.; 2]);
            }
            if i == expected {
                assert!(frame[1] > 0.06 && frame[0] == 0.);
            }
            if i == 2 * expected {
                assert!(frame[0] > 0.002 && frame[1].abs() < 0.00001);
            }
            if i > (4.6 * rate) as usize {
                assert_eq!(frame, [0.; 2]);
            }
        }
    }
}

#[cfg(test)]
mod hall_tests {
    use super::*;

    #[test]
    fn equal_decay_per_metre_and_a_faster_high_frequency_tail() {
        for rate in [44100., 48000., 96000.] {
            for (room, pulse, neon, sleep) in [
                (0.56, 1., 0., 0.),
                (0.73, 0., 0., 0.),
                (0.88, 0., 1., 0.),
                (0.82, 0., 0., 1.),
            ] {
                let mut hall = Hall::new(rate);
                hall.update(room, pulse, neon, sleep);
                assert!(hall.air_time < hall.body_time);
                for path in &hall.paths {
                    for (gain, time) in path
                        .reflect
                        .into_iter()
                        .zip([hall.body_time, hall.air_time])
                    {
                        assert!(0. < gain && gain < 1.);
                        let at_end = gain.powf(time / path.flight_seconds);
                        assert!((at_end - 0.001).abs() < 0.000002);
                    }
                }
            }
        }
    }

    #[test]
    fn an_actual_room_impulse_has_a_stereo_tail_then_clears_in_both_bands() {
        let rate = 48000.;
        let mut hall = Hall::new(rate);
        hall.update(0.56, 1., 0., 0.);
        let mut power = [[0_f64; 4]; 4];
        let mut edge = [0.; 2];
        let mut low = [0.; 2];
        let high_cut = pole(3400., rate);
        let low_cut = pole(360., rate);
        for i in 0..(rate * 4.) as usize {
            let y = hall.process(if i == 0 { [1., 0.] } else { [0.; 2] });
            assert!(y.iter().all(|x| x.is_finite()));
            if i < 1500 {
                assert_eq!(y, [0.; 2])
            }
            for (k, sample) in y.into_iter().enumerate() {
                edge[k] += high_cut * (sample - edge[k]);
                low[k] += low_cut * (sample - low[k]);
            }
            let bucket = match i {
                2400..12000 => 0,
                24000..33600 => 1,
                57600..67200 => 2,
                144000..153600 => 3,
                _ => continue,
            };
            for (k, sample) in y.into_iter().enumerate() {
                power[bucket][0] += f64::from(edge[k] - low[k]).powi(2);
                power[bucket][1] += f64::from(sample - edge[k]).powi(2);
            }
            power[bucket][2] += f64::from(y[0] + y[1]).powi(2);
            power[bucket][3] += f64::from(y[0] - y[1]).powi(2);
        }
        for i in 0..4 {
            assert!(power[0][i] > 1e-4);
            assert!(power[1][i] > 1e-6 && power[1][i] < power[0][i]);
            assert!(power[2][i] < power[1][i]);
            assert!(power[3][i] < power[0][i] * 1e-6);
        }
        assert!(power[1][1] / power[0][1] < power[1][0] / power[0][0]);
    }
}
