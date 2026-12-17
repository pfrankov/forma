//! Band-limited oscillator edges, time-varying state variable filter and antialiased saturation.
pub(crate) fn saw(phase: f32, step: f32) -> f32 {
    let mut v = 2. * phase - 1.;
    if phase < step {
        let u = phase / step;
        v -= 2. * u - u * u - 1.;
    } else if phase > 1. - step {
        let u = (phase - 1.) / step;
        v -= u * u + 2. * u + 1.;
    }
    v
}
#[derive(Default, Copy, Clone)]
pub(crate) struct Filter {
    pub(crate) first: f32,
    second: f32,
}
impl Filter {
    #[inline(always)]
    pub(crate) fn low(&mut self, x: f32, corner: f32, resonance: f32) -> f32 {
        self.split(x, corner, resonance).0
    }
    #[inline(always)]
    pub(crate) fn split(&mut self, x: f32, corner: f32, resonance: f32) -> (f32, f32) {
        let k = 1. / (1. + corner * (corner + resonance));
        let a = (self.first + corner * (x - self.second)) * k;
        let b = self.second + corner * a;
        self.first = 2. * a - self.first;
        self.second = 2. * b - self.second;
        (b, a)
    }
}

// First-order antiderivative antialiasing of x / sqrt(1 + k x²).
// Rationalising the divided difference eliminates the small-delta case.
// Store the previous root, so the audio path costs one square root.
#[derive(Clone, Copy, Default)]
pub(crate) struct Saturator {
    k: f32,
    bias: f32,
    dc: f32,
    prev: f32,
    root: f32,
}
impl Saturator {
    pub(crate) fn new(k: f32, bias: f32) -> Self {
        let root = (1. + k * bias * bias).sqrt();
        Self {
            k,
            bias,
            dc: bias / root,
            prev: bias,
            root,
        }
    }
    #[inline]
    pub(crate) fn run(&mut self, x: f32) -> f32 {
        let v = x + self.bias;
        let y = (1. + self.k * v * v).sqrt();
        let out = (v + self.prev) / (y + self.root) - self.dc;
        self.prev = v;
        self.root = y;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturator_is_finite_unbiased_and_matches_the_integrated_curve() {
        for (k, bias) in [
            (0.19, 0.),
            (0.51, 0.22),
            (0.87, -0.052),
            (26. * 26., 0.),
            (29. * 29., 0.),
        ] {
            let mut s = Saturator::new(k, bias);
            assert_eq!(s.run(0.), 0.);
            let raw = |v: f32| v / (1. + k * v * v).sqrt();
            let mut last = 0.;
            for x in [-0.55, -0.55, -0.5500001, 0.8, 0.75, -0.01, 0., 0.] {
                let y = s.run(x);
                let expected = (0..1024)
                    .map(|i| {
                        let v = last + (x - last) * (i as f32 + 0.5) / 1024.;
                        raw(v + bias) - raw(bias)
                    })
                    .sum::<f32>()
                    / 1024.;
                assert!(
                    (y - expected).abs() < 0.000012,
                    "{k} {bias} {x} {y} {expected}"
                );
                last = x;
            }
        }
    }
}
