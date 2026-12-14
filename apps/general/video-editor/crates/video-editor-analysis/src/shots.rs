use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use rikka_types::{Flow, PixelSize};

use crate::error::{Error, Result};

const DETECT_SIDE: u32 = 128;
const ADAPTIVE_RATIO: f32 = 3.0;
const LEAST_CHANGE: f32 = 15.0;
const NEIGHBOURS: usize = 2;
const SHORTEST_SHOT: f64 = 0.5;
const CHANGED_SIZE: f32 = 255.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Shots {
    pub rate: f64,
    pub frames: u64,
    pub cuts: Vec<u64>,
}

impl Shots {
    #[must_use]
    pub fn spans(&self) -> Vec<Range<Duration>> {
        let at = |frame: u64| Duration::from_nanos((frame as f64 * 1e9 / self.rate).ceil() as u64);
        let mut starts = vec![0];
        starts.extend(self.cuts.iter().copied());
        starts
            .iter()
            .zip(starts.iter().skip(1).chain([&self.frames]))
            .map(|(start, end)| at(*start)..at(*end))
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct Detector {
    previous: Option<(u32, u32, Vec<[f32; 3]>)>,
    changes: Vec<f32>,
}

impl Detector {
    #[must_use]
    pub fn new() -> Detector {
        Detector::default()
    }

    pub fn push(&mut self, rgba: &[u8], width: u32, height: u32) {
        let colours: Vec<[f32; 3]> = rgba.as_chunks::<4>().0.iter().map(hsv).collect();
        let change = match &self.previous {
            None => 0.0,
            Some((was_width, was_height, _)) if (*was_width, *was_height) != (width, height) => {
                CHANGED_SIZE
            }
            Some((_, _, previous)) => {
                let total: f32 = previous
                    .iter()
                    .zip(&colours)
                    .map(|(before, now)| {
                        before
                            .iter()
                            .zip(now)
                            .map(|(one, other)| (one - other).abs())
                            .sum::<f32>()
                            / 3.0
                    })
                    .sum();
                total / colours.len().max(1) as f32
            }
        };
        self.changes.push(change);
        self.previous = Some((width, height, colours));
    }

    #[must_use]
    pub fn finish(self, rate: f64) -> Shots {
        let shortest = (rate * SHORTEST_SHOT).round().max(1.0) as usize;
        let changes = &self.changes;
        let mut cuts = Vec::new();
        let mut last = 0;
        for (index, change) in changes.iter().enumerate().skip(1) {
            let around: Vec<f32> = (index.saturating_sub(NEIGHBOURS).max(1)..index)
                .chain(index + 1..(index + 1 + NEIGHBOURS).min(changes.len()))
                .map(|neighbour| changes[neighbour])
                .collect();
            let usual = around.iter().sum::<f32>() / around.len().max(1) as f32;
            let ratio = match usual > f32::EPSILON {
                true => change / usual,
                false => f32::INFINITY,
            };
            if *change >= LEAST_CHANGE && ratio >= ADAPTIVE_RATIO && index - last >= shortest {
                cuts.push(index as u64);
                last = index;
            }
        }
        Shots {
            rate,
            frames: changes.len() as u64,
            cuts,
        }
    }
}

pub fn detect(path: &Path, rate: f64, stopped: &(dyn Fn() -> bool + Sync)) -> Result<Shots> {
    let mut detector = Detector::new();
    let frame = Duration::from_secs_f64(1.0 / rate);
    let read = rikka_video::sample(path)
        .with_max_size(PixelSize::new(DETECT_SIDE, DETECT_SIDE))
        .starting_at(frame / 2)
        .every(frame)
        .each(|_, image| {
            let (width, height) = image.dimensions();
            detector.push(&image.rgba8(), width, height);
            match stopped() {
                true => Flow::Cancel,
                false => Flow::Continue,
            }
        });
    match read {
        Ok(()) => Ok(detector.finish(rate)),
        Err(rikka_video::Error::Cancelled) => Err(Error::Stopped),
        Err(error) => Err(error.into()),
    }
}

fn hsv(pixel: &[u8; 4]) -> [f32; 3] {
    let [red, green, blue] = [pixel[0], pixel[1], pixel[2]].map(f32::from);
    let value = red.max(green).max(blue);
    let least = red.min(green).min(blue);
    let spread = value - least;
    let saturation = match value > 0.0 {
        true => spread / value * 255.0,
        false => 0.0,
    };
    let hue = match spread > 0.0 {
        false => 0.0,
        true if value == red => 60.0 * ((green - blue) / spread).rem_euclid(6.0),
        true if value == green => 60.0 * ((blue - red) / spread + 2.0),
        true => 60.0 * ((red - green) / spread + 4.0),
    };
    [hue / 2.0, saturation, value]
}
