use std::ops::Range;
use std::time::Duration;

use crate::biquad::Biquad;
use crate::error::{Result, checked};
use crate::oversampler::Oversampler;

pub const SHORT_TERM_STEP: Duration = Duration::from_millis(100);

const SUB_BLOCKS_PER_SECOND: u32 = 10;
const MOMENTARY_BLOCKS: usize = 4;
const SHORT_TERM_BLOCKS: usize = 30;
const ABSOLUTE_GATE: f64 = -70.0;
const RELATIVE_GATE: f64 = -10.0;
const RANGE_GATE: f64 = -20.0;
const RANGE_LOW: f64 = 0.10;
const RANGE_HIGH: f64 = 0.95;
const OFFSET: f64 = -0.691;
const SURROUND: f64 = 1.41;
const SURROUND_LAYOUT: usize = 6;
const LOW_FREQUENCY_CHANNEL: usize = 3;

#[derive(Debug)]
pub struct Meter {
    channels: usize,
    weights: Vec<f64>,
    filters: Vec<[Biquad; 2]>,
    sub_block: usize,
    filled: usize,
    energy: f64,
    sub_blocks: Vec<f64>,
    sample_peak: f32,
    oversampler: Oversampler,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loudness {
    pub integrated: Option<f32>,
    pub range: Option<f32>,
    pub momentary_max: Option<f32>,
    pub short_term_max: Option<f32>,
    pub true_peak: Option<f32>,
    pub sample_peak: Option<f32>,
    pub short_term: Vec<Option<f32>>,
    sub_blocks: Vec<f64>,
}

impl Meter {
    pub fn new(channels: u16, sample_rate: u32) -> Result<Meter> {
        checked(channels, sample_rate)?;
        let channels = usize::from(channels);
        let weights = (0..channels)
            .map(|channel| match (channels, channel) {
                (SURROUND_LAYOUT, LOW_FREQUENCY_CHANNEL) => 0.0,
                (SURROUND_LAYOUT, 4 | 5) => SURROUND,
                _ => 1.0,
            })
            .collect();
        Ok(Meter {
            channels,
            weights,
            filters: vec![
                [
                    Biquad::k_shelf(sample_rate),
                    Biquad::k_high_pass(sample_rate)
                ];
                channels
            ],
            sub_block: (sample_rate / SUB_BLOCKS_PER_SECOND).max(1) as usize,
            filled: 0,
            energy: 0.0,
            sub_blocks: Vec::new(),
            sample_peak: 0.0,
            oversampler: Oversampler::new(channels, sample_rate),
        })
    }

    pub fn push(&mut self, interleaved: &[f32]) {
        for frame in interleaved.chunks_exact(self.channels) {
            for ((sample, filters), weight) in
                frame.iter().zip(&mut self.filters).zip(&self.weights)
            {
                let shelved = filters[0].process(f64::from(*sample));
                let weighted = filters[1].process(shelved);
                self.energy += weight * weighted * weighted;
                self.sample_peak = self.sample_peak.max(sample.abs());
            }
            self.oversampler.push(frame);
            self.filled += 1;
            if self.filled == self.sub_block {
                self.sub_blocks.push(self.energy / self.sub_block as f64);
                self.energy = 0.0;
                self.filled = 0;
            }
        }
    }

    #[must_use]
    pub fn finish(self) -> Loudness {
        Loudness::from_energies(
            self.sub_blocks,
            decibels(self.sample_peak),
            decibels(self.oversampler.peak().max(self.sample_peak)),
        )
    }
}

impl Loudness {
    #[must_use]
    pub fn from_energies(
        energies: Vec<f64>,
        sample_peak: Option<f32>,
        true_peak: Option<f32>,
    ) -> Loudness {
        let momentary = windows(&energies, MOMENTARY_BLOCKS);
        let short_term_full = windows(&energies, SHORT_TERM_BLOCKS);
        let short_term = (0..energies.len())
            .map(|end| {
                let start = (end + 1).saturating_sub(SHORT_TERM_BLOCKS);
                level(mean(&energies[start..=end]))
            })
            .collect();
        Loudness {
            integrated: gated(&momentary).map(|energy| energy as f32),
            range: range(&short_term_full),
            momentary_max: loudest(&momentary),
            short_term_max: loudest(&short_term_full),
            true_peak,
            sample_peak,
            short_term,
            sub_blocks: energies,
        }
    }

    #[must_use]
    pub fn energies(&self) -> &[f64] {
        &self.sub_blocks
    }

    #[must_use]
    pub fn integrated_over(&self, span: Range<Duration>) -> Option<f32> {
        let step = SHORT_TERM_STEP.as_secs_f64();
        let first = (span.start.as_secs_f64() / step).floor() as usize;
        let past = ((span.end.as_secs_f64() / step).ceil() as usize).min(self.sub_blocks.len());
        if first >= past {
            return None;
        }
        let momentary = windows(&self.sub_blocks[first..past], MOMENTARY_BLOCKS);
        let momentary = match momentary.is_empty() {
            true => vec![mean(&self.sub_blocks[first..past])],
            false => momentary,
        };
        gated(&momentary).map(|energy| energy as f32)
    }
}

fn windows(sub_blocks: &[f64], length: usize) -> Vec<f64> {
    sub_blocks.windows(length).map(mean).collect()
}

fn mean(energies: &[f64]) -> f64 {
    match energies.is_empty() {
        true => 0.0,
        false => energies.iter().sum::<f64>() / energies.len() as f64,
    }
}

fn level(energy: f64) -> Option<f32> {
    (energy > 0.0).then(|| (OFFSET + 10.0 * energy.log10()) as f32)
}

fn loudness(energy: f64) -> f64 {
    match energy > 0.0 {
        true => OFFSET + 10.0 * energy.log10(),
        false => f64::NEG_INFINITY,
    }
}

fn gated(blocks: &[f64]) -> Option<f64> {
    let audible: Vec<f64> = blocks
        .iter()
        .copied()
        .filter(|energy| loudness(*energy) > ABSOLUTE_GATE)
        .collect();
    if audible.is_empty() {
        return None;
    }
    let threshold = loudness(mean(&audible)) + RELATIVE_GATE;
    let kept: Vec<f64> = audible
        .into_iter()
        .filter(|energy| loudness(*energy) > threshold)
        .collect();
    Some(loudness(mean(&kept)))
}

fn range(short_term: &[f64]) -> Option<f32> {
    let audible: Vec<f64> = short_term
        .iter()
        .copied()
        .filter(|energy| loudness(*energy) > ABSOLUTE_GATE)
        .collect();
    if audible.is_empty() {
        return None;
    }
    let threshold = loudness(mean(&audible)) + RANGE_GATE;
    let mut kept: Vec<f64> = audible
        .into_iter()
        .map(loudness)
        .filter(|level| *level > threshold)
        .collect();
    kept.sort_by(f64::total_cmp);
    let at = |share: f64| kept[((kept.len() - 1) as f64 * share).round() as usize];
    Some((at(RANGE_HIGH) - at(RANGE_LOW)) as f32)
}

fn loudest(blocks: &[f64]) -> Option<f32> {
    blocks
        .iter()
        .copied()
        .fold(None, |loudest: Option<f64>, energy| match loudest {
            Some(loudest) if loudest >= energy => Some(loudest),
            _ => Some(energy),
        })
        .and_then(level)
}

fn decibels(peak: f32) -> Option<f32> {
    (peak > 0.0).then(|| 20.0 * peak.log10())
}
