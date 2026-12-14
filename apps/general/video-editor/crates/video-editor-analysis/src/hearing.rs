use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rikka_audio_analysis::{Levels, Loudness, Meter, Metering, Rhythm, Tempo};
use video_editor_export::{CHANNELS, Mixdown};
use video_editor_project::Project;

use crate::error::{Error, Result};

pub const PROGRAM_RATE: u32 = 48_000;
const CHUNK_FRAMES: usize = 1 << 14;

#[derive(Clone, Debug, PartialEq)]
pub struct Hearing {
    pub sample_rate: u32,
    pub channels: u16,
    pub duration: Duration,
    pub loudness: Loudness,
    pub levels: Levels,
    pub tempo: Tempo,
}

struct Listening {
    sample_rate: u32,
    channels: u16,
    frames: u64,
    meter: Meter,
    metering: Metering,
    rhythm: Rhythm,
}

impl Listening {
    fn new(channels: u16, sample_rate: u32) -> Result<Listening> {
        Ok(Listening {
            sample_rate,
            channels,
            frames: 0,
            meter: Meter::new(channels, sample_rate)?,
            metering: Metering::new(channels, sample_rate)?,
            rhythm: Rhythm::new(channels, sample_rate)?,
        })
    }

    fn push(&mut self, interleaved: &[f32]) {
        self.frames += (interleaved.len() / usize::from(self.channels)) as u64;
        self.meter.push(interleaved);
        self.metering.push(interleaved);
        self.rhythm.push(interleaved);
    }

    fn finish(self) -> Hearing {
        Hearing {
            sample_rate: self.sample_rate,
            channels: self.channels,
            duration: Duration::from_secs_f64(self.frames as f64 / f64::from(self.sample_rate)),
            loudness: self.meter.finish(),
            levels: self.metering.finish(),
            tempo: self.rhythm.finish(),
        }
    }
}

pub fn hear(path: &Path, stopped: &(dyn Fn() -> bool + Sync)) -> Result<Hearing> {
    let mut decoder = rikka_audio_decode::read(path).decoder()?;
    let mut listening = Listening::new(decoder.channels(), decoder.sample_rate())?;
    let mut decoded = Vec::new();
    loop {
        let more = decoder.read(&mut decoded)?;
        let whole =
            decoded.len() / usize::from(listening.channels) * usize::from(listening.channels);
        listening.push(&decoded[..whole]);
        decoded.drain(..whole);
        if stopped() {
            return Err(Error::Stopped);
        }
        if !more {
            return Ok(listening.finish());
        }
    }
}

pub fn hear_program(
    project: Arc<Project>,
    span: Range<i64>,
    stopped: &(dyn Fn() -> bool + Sync),
) -> Result<Hearing> {
    let seconds = (span.end - span.start).max(0) as f64 / project.rate().per_second();
    let mut remaining = (seconds * f64::from(PROGRAM_RATE)).round() as usize;
    let mut mixdown = Mixdown::new(project, span.start, PROGRAM_RATE);
    let mut listening = Listening::new(CHANNELS, PROGRAM_RATE)?;
    let mut block = vec![0.0; CHUNK_FRAMES * usize::from(CHANNELS)];
    while remaining > 0 {
        let frames = remaining.min(CHUNK_FRAMES);
        let samples = &mut block[..frames * usize::from(CHANNELS)];
        mixdown.fill(samples);
        listening.push(samples);
        remaining -= frames;
        if stopped() {
            return Err(Error::Stopped);
        }
    }
    Ok(listening.finish())
}
