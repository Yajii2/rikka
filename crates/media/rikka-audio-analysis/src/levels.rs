use std::ops::Range;
use std::time::Duration;

use crate::error::{Result, checked};

pub const LEVEL_STEP: Duration = Duration::from_millis(10);

const WINDOWS_PER_SECOND: u32 = 100;
const FLOOR_DB: f32 = -120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Silence {
    pub start: Duration,
    pub end: Duration,
}

#[derive(Debug)]
pub struct Metering {
    channels: usize,
    window: usize,
    filled: usize,
    energies: Vec<f64>,
    levels: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels {
    levels: Vec<f32>,
}

impl Metering {
    pub fn new(channels: u16, sample_rate: u32) -> Result<Metering> {
        checked(channels, sample_rate)?;
        Ok(Metering {
            channels: usize::from(channels),
            window: (sample_rate / WINDOWS_PER_SECOND).max(1) as usize,
            filled: 0,
            energies: vec![0.0; usize::from(channels)],
            levels: Vec::new(),
        })
    }

    pub fn push(&mut self, interleaved: &[f32]) {
        for frame in interleaved.chunks_exact(self.channels) {
            for (energy, sample) in self.energies.iter_mut().zip(frame) {
                *energy += f64::from(*sample) * f64::from(*sample);
            }
            self.filled += 1;
            if self.filled == self.window {
                self.close_window();
            }
        }
    }

    #[must_use]
    pub fn finish(mut self) -> Levels {
        if self.filled > 0 {
            self.close_window();
        }
        Levels {
            levels: self.levels,
        }
    }

    fn close_window(&mut self) {
        let loudest = self
            .energies
            .iter()
            .map(|energy| energy / self.filled as f64)
            .fold(0.0, f64::max);
        self.levels.push(match loudest > 0.0 {
            true => ((10.0 * loudest.log10()) as f32).max(FLOOR_DB),
            false => FLOOR_DB,
        });
        self.filled = 0;
        self.energies.fill(0.0);
    }
}

impl Levels {
    #[must_use]
    pub fn from_decibels(levels: Vec<f32>) -> Levels {
        Levels { levels }
    }

    #[must_use]
    pub fn decibels(&self) -> &[f32] {
        &self.levels
    }

    #[must_use]
    pub fn duration(&self) -> Duration {
        LEVEL_STEP * self.levels.len() as u32
    }

    #[must_use]
    pub fn loudest_in(&self, span: Range<Duration>) -> Option<f32> {
        self.levels[self.indices(span)]
            .iter()
            .copied()
            .reduce(f32::max)
    }

    #[must_use]
    pub fn silences(&self, threshold_db: f32, shortest: Duration) -> Vec<Silence> {
        let shortest = shortest.as_millis().div_ceil(LEVEL_STEP.as_millis()) as usize;
        let at = |index: usize| LEVEL_STEP * index as u32;
        let mut found = Vec::new();
        let mut quiet_since = None;
        for (index, level) in self.levels.iter().enumerate() {
            match (*level < threshold_db, quiet_since) {
                (true, None) => quiet_since = Some(index),
                (false, Some(start)) => {
                    quiet_since = None;
                    if index - start >= shortest {
                        found.push(Silence {
                            start: at(start),
                            end: at(index),
                        });
                    }
                }
                (true, Some(_)) | (false, None) => {}
            }
        }
        if let Some(start) = quiet_since
            && self.levels.len() - start >= shortest
        {
            found.push(Silence {
                start: at(start),
                end: at(self.levels.len()),
            });
        }
        found
    }

    fn indices(&self, span: Range<Duration>) -> Range<usize> {
        let step = LEVEL_STEP.as_secs_f64();
        let first = ((span.start.as_secs_f64() / step).floor() as usize).min(self.levels.len());
        let past = ((span.end.as_secs_f64() / step).ceil() as usize).min(self.levels.len());
        first..past.max(first)
    }
}
