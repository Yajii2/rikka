use std::f32::consts::PI;
use std::time::Duration;

use rikka_fft::RealFft;

use crate::error::{Result, checked};

const FRAME_SECONDS: f32 = 0.064;
const HOPS_PER_FRAME: usize = 4;
const BANDS: usize = 40;
const LOWEST_BAND: f32 = 40.0;
const HIGHEST_BAND: f32 = 8_000.0;
const COMPRESSION: f32 = 1_000.0;
const SLOWEST: f32 = 30.0;
const FASTEST: f32 = 300.0;
const LIKELIEST: f32 = 120.0;
const SPREAD_OCTAVES: f32 = 1.0;
const TIGHTNESS: f32 = 100.0;
const SHORTEST_PERIODS: f32 = 4.0;
const PEAK_REACH: f32 = 0.03;
const MEAN_REACH: f32 = 0.1;
const PEAK_DELTA: f32 = 0.07;
const PEAK_GAP: f32 = 0.03;
const WEAK_EDGE: f32 = 0.5;

#[derive(Debug)]
pub struct Rhythm {
    channels: usize,
    sample_rate: u32,
    frame: usize,
    hop: usize,
    fft: RealFft,
    window: Vec<f32>,
    bands: Vec<std::ops::Range<usize>>,
    pending: Vec<f32>,
    windowed: Vec<f32>,
    spectrum: Vec<f32>,
    previous: Option<Vec<f32>>,
    envelope: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tempo {
    pub bpm: Option<f32>,
    pub beats: Vec<Duration>,
    pub onsets: Vec<Duration>,
}

impl Rhythm {
    pub fn new(channels: u16, sample_rate: u32) -> Result<Rhythm> {
        checked(channels, sample_rate)?;
        let wanted = (sample_rate as f32 * FRAME_SECONDS) as usize;
        let frame = 1 << wanted.max(2).ilog2();
        let hop = frame / HOPS_PER_FRAME;
        let window = (0..frame)
            .map(|n| 0.5 - 0.5 * (2.0 * PI * n as f32 / frame as f32).cos())
            .collect();
        Ok(Rhythm {
            channels: usize::from(channels),
            sample_rate,
            frame,
            hop,
            fft: RealFft::new(frame),
            window,
            bands: bands(frame, sample_rate),
            pending: Vec::with_capacity(frame * 2),
            windowed: vec![0.0; frame],
            spectrum: vec![0.0; frame],
            previous: None,
            envelope: Vec::new(),
        })
    }

    pub fn push(&mut self, interleaved: &[f32]) {
        let scale = 1.0 / self.channels as f32;
        for frame in interleaved.chunks_exact(self.channels) {
            self.pending.push(frame.iter().sum::<f32>() * scale);
            if self.pending.len() == self.frame {
                self.analyse();
                self.pending.drain(..self.hop);
            }
        }
    }

    #[must_use]
    pub fn finish(self) -> Tempo {
        let rate = self.sample_rate as f32 / self.hop as f32;
        let offset = self.frame as f32 / 2.0 / self.sample_rate as f32;
        let at = |index: usize| Duration::from_secs_f32(index as f32 / rate + offset);
        let onsets = peaks(&self.envelope, rate).into_iter().map(at).collect();
        let Some(period) = period(&self.envelope, rate) else {
            return Tempo {
                bpm: None,
                beats: Vec::new(),
                onsets,
            };
        };
        Tempo {
            bpm: Some(60.0 * rate / period),
            beats: beats(&self.envelope, period).into_iter().map(at).collect(),
            onsets,
        }
    }

    fn analyse(&mut self) {
        for ((windowed, sample), weight) in self
            .windowed
            .iter_mut()
            .zip(&self.pending)
            .zip(&self.window)
        {
            *windowed = sample * weight;
        }
        self.fft.forward_ordered(&self.windowed, &mut self.spectrum);
        let norm = 1.0 / self.frame as f32;
        let magnitude = |bin: usize| -> f32 {
            let (real, imaginary) = (self.spectrum[2 * bin], self.spectrum[2 * bin + 1]);
            real.hypot(imaginary) * norm
        };
        let levels: Vec<f32> = self
            .bands
            .iter()
            .map(|band| {
                let energy: f32 = band.clone().map(magnitude).sum();
                (1.0 + COMPRESSION * energy).ln()
            })
            .collect();
        let flux = match &self.previous {
            Some(previous) => levels
                .iter()
                .zip(previous)
                .map(|(level, before)| (level - before).max(0.0))
                .sum(),
            None => 0.0,
        };
        self.envelope.push(flux);
        self.previous = Some(levels);
    }
}

fn bands(frame: usize, sample_rate: u32) -> Vec<std::ops::Range<usize>> {
    let bin_hz = sample_rate as f32 / frame as f32;
    let top = HIGHEST_BAND.min(sample_rate as f32 * 0.45);
    let ratio = (top / LOWEST_BAND).powf(1.0 / BANDS as f32);
    let last_bin = frame / 2 - 1;
    let mut ranges = Vec::with_capacity(BANDS);
    let mut low = LOWEST_BAND;
    let mut next_bin = 1;
    for _ in 0..BANDS {
        let high = low * ratio;
        let end = ((high / bin_hz).round() as usize).clamp(next_bin + 1, last_bin + 1);
        if next_bin <= last_bin {
            ranges.push(next_bin.max((low / bin_hz).round() as usize)..end);
        }
        next_bin = end;
        low = high;
    }
    ranges.retain(|range| !range.is_empty());
    ranges
}

fn period(envelope: &[f32], rate: f32) -> Option<f32> {
    let shortest = (60.0 * rate / FASTEST).floor().max(1.0) as usize;
    let longest = (60.0 * rate / SLOWEST).ceil() as usize;
    if envelope.len() < (longest as f32 * SHORTEST_PERIODS / 2.0) as usize {
        return None;
    }
    let mean = envelope.iter().sum::<f32>() / envelope.len() as f32;
    let centred: Vec<f32> = envelope.iter().map(|value| value - mean).collect();
    let longest = longest.min(centred.len() - 1);
    let correlation: Vec<f32> = (0..=longest + 1)
        .map(|lag| {
            centred[lag.min(centred.len())..]
                .iter()
                .zip(&centred)
                .map(|(late, early)| late * early)
                .sum()
        })
        .collect();
    if correlation[0] <= 0.0 {
        return None;
    }
    let weight = |lag: f32| {
        let bpm = 60.0 * rate / lag;
        let octaves = (bpm / LIKELIEST).log2() / SPREAD_OCTAVES;
        (-0.5 * octaves * octaves).exp()
    };
    let best = (shortest..=longest)
        .max_by(|one, other| {
            (correlation[*one] * weight(*one as f32))
                .total_cmp(&(correlation[*other] * weight(*other as f32)))
        })
        .filter(|lag| correlation[*lag] > 0.0)?;
    let (before, here, after) = (
        correlation[best - 1],
        correlation[best],
        correlation[best + 1],
    );
    let curvature = before - 2.0 * here + after;
    let shift = match curvature.abs() > f32::EPSILON {
        true => (0.5 * (before - after) / curvature).clamp(-0.5, 0.5),
        false => 0.0,
    };
    Some(best as f32 + shift)
}

fn beats(envelope: &[f32], period: f32) -> Vec<usize> {
    let mean = envelope.iter().sum::<f32>() / envelope.len() as f32;
    let deviation = (envelope
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f32>()
        / envelope.len() as f32)
        .sqrt();
    if deviation <= 0.0 {
        return Vec::new();
    }
    let normal: Vec<f32> = envelope.iter().map(|value| value / deviation).collect();
    let reach = period.round() as isize;
    let kernel: Vec<f32> = (-reach..=reach)
        .map(|offset| (-0.5 * (offset as f32 * 32.0 / period).powi(2)).exp())
        .collect();
    let local: Vec<f32> = (0..normal.len() as isize)
        .map(|index| {
            kernel
                .iter()
                .enumerate()
                .filter_map(|(at, weight)| {
                    let source = index + at as isize - reach;
                    usize::try_from(source)
                        .ok()
                        .and_then(|source| normal.get(source))
                        .map(|value| value * weight)
                })
                .sum()
        })
        .collect();
    let started = local.iter().copied().fold(0.0, f32::max) * 0.01;
    let mut score = vec![0.0f32; local.len()];
    let mut back: Vec<Option<usize>> = vec![None; local.len()];
    let mut begun = false;
    for index in 0..local.len() {
        let from = index as f32 - 2.0 * period;
        let to = index as f32 - period / 2.0;
        let window = (to >= 0.0).then(|| from.round().max(0.0) as usize..=to.round() as usize);
        let best = window
            .into_iter()
            .flatten()
            .filter(|previous| *previous < index)
            .map(|previous| {
                let gap = (index - previous) as f32 / period;
                (previous, score[previous] - TIGHTNESS * gap.ln().powi(2))
            })
            .max_by(|one, other| one.1.total_cmp(&other.1));
        match best {
            Some((previous, value)) if begun => {
                score[index] = local[index] + value;
                back[index] = Some(previous);
            }
            _ => score[index] = local[index],
        }
        begun |= local[index] > started;
    }
    let Some(last) = last_beat(&score) else {
        return Vec::new();
    };
    let mut found = vec![last];
    let mut current = last;
    while let Some(previous) = back[current] {
        found.push(previous);
        current = previous;
    }
    found.reverse();
    trimmed(found, &local)
}

fn last_beat(score: &[f32]) -> Option<usize> {
    let maxima: Vec<usize> = (1..score.len().saturating_sub(1))
        .filter(|index| score[*index] > score[index - 1] && score[*index] >= score[index + 1])
        .collect();
    let mut values: Vec<f32> = maxima.iter().map(|index| score[*index]).collect();
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    let threshold = 0.5 * values[values.len() / 2];
    maxima
        .into_iter()
        .rev()
        .find(|index| score[*index] >= threshold)
}

fn trimmed(beats: Vec<usize>, local: &[f32]) -> Vec<usize> {
    let strengths: Vec<f32> = beats.iter().map(|beat| local[*beat]).collect();
    let typical = (strengths.iter().map(|value| value * value).sum::<f32>()
        / strengths.len().max(1) as f32)
        .sqrt();
    let threshold = WEAK_EDGE * typical;
    let first = strengths.iter().position(|value| *value >= threshold);
    let last = strengths.iter().rposition(|value| *value >= threshold);
    match (first, last) {
        (Some(first), Some(last)) => beats[first..=last].to_vec(),
        _ => Vec::new(),
    }
}

fn peaks(envelope: &[f32], rate: f32) -> Vec<usize> {
    let lowest = envelope.iter().copied().fold(f32::INFINITY, f32::min);
    let highest = envelope.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if envelope.is_empty() || highest <= lowest {
        return Vec::new();
    }
    let normal: Vec<f32> = envelope
        .iter()
        .map(|value| (value - lowest) / (highest - lowest))
        .collect();
    let peak_reach = (PEAK_REACH * rate).round().max(1.0) as usize;
    let mean_reach = (MEAN_REACH * rate).round().max(1.0) as usize;
    let gap = (PEAK_GAP * rate).round() as usize;
    let mut found: Vec<usize> = Vec::new();
    for (index, value) in normal.iter().enumerate() {
        let around =
            |reach: usize| index.saturating_sub(reach)..(index + reach + 1).min(normal.len());
        let neighbourhood = &normal[around(peak_reach)];
        if neighbourhood.iter().any(|other| other > value) {
            continue;
        }
        let averaged = &normal[around(mean_reach)];
        let mean = averaged.iter().sum::<f32>() / averaged.len() as f32;
        if *value < mean + PEAK_DELTA {
            continue;
        }
        if found.last().is_some_and(|last| index - last <= gap) {
            continue;
        }
        found.push(index);
    }
    found
}
