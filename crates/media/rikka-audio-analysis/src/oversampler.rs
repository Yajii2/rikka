use std::f64::consts::PI;

const PHASE_TAPS: usize = 16;

#[derive(Debug)]
pub(crate) struct Oversampler {
    phases: Vec<[f32; PHASE_TAPS]>,
    history: Vec<[f32; PHASE_TAPS * 2]>,
    cursor: usize,
    peak: f32,
}

impl Oversampler {
    pub(crate) fn new(channels: usize, sample_rate: u32) -> Oversampler {
        let factor = match sample_rate {
            ..96_000 => 4,
            96_000..192_000 => 2,
            _ => 1,
        };
        Oversampler {
            phases: phases(factor),
            history: vec![[0.0; PHASE_TAPS * 2]; channels],
            cursor: 0,
            peak: 0.0,
        }
    }

    pub(crate) fn push(&mut self, frame: &[f32]) {
        self.cursor = (self.cursor + PHASE_TAPS - 1) % PHASE_TAPS;
        for (history, sample) in self.history.iter_mut().zip(frame) {
            history[self.cursor] = *sample;
            history[self.cursor + PHASE_TAPS] = *sample;
            let recent = &history[self.cursor..self.cursor + PHASE_TAPS];
            for phase in &self.phases {
                let sum: f32 = phase
                    .iter()
                    .zip(recent)
                    .map(|(coefficient, sample)| coefficient * sample)
                    .sum();
                self.peak = self.peak.max(sum.abs());
            }
        }
    }

    pub(crate) fn peak(&self) -> f32 {
        self.peak
    }
}

fn phases(factor: usize) -> Vec<[f32; PHASE_TAPS]> {
    if factor == 1 {
        let mut identity = [0.0; PHASE_TAPS];
        identity[0] = 1.0;
        return vec![identity];
    }
    let total = factor * PHASE_TAPS;
    let centre = (total - 1) as f64 / 2.0;
    let response: Vec<f64> = (0..total)
        .map(|n| {
            let x = (n as f64 - centre) / factor as f64;
            let sinc = match x.abs() < 1e-12 {
                true => 1.0,
                false => (PI * x).sin() / (PI * x),
            };
            let position = n as f64 / (total - 1) as f64;
            let window =
                0.42 - 0.5 * (2.0 * PI * position).cos() + 0.08 * (4.0 * PI * position).cos();
            sinc * window
        })
        .collect();
    (0..factor)
        .map(|phase| {
            let mut taps = [0.0; PHASE_TAPS];
            for (tap, slot) in taps.iter_mut().enumerate() {
                *slot = response[phase + factor * tap];
            }
            let sum: f64 = taps.iter().sum();
            taps.map(|tap| (tap / sum) as f32)
        })
        .collect()
}
