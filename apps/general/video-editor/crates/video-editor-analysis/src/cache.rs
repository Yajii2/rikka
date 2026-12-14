use std::path::Path;
use std::time::Duration;

use rikka_audio_analysis::{Levels, Loudness, Tempo};
use rikka_file_format::{BinaryFormat, DecodeError, Reader, SourceStamp, Writer};

use crate::error::{Error, Result};
use crate::hearing::Hearing;
use crate::shots::Shots;

pub(crate) const HEARING: Cached = Cached {
    format: BinaryFormat::new("sound analysis cache", *b"RKHEAR\0\0"),
    extension: "hearing",
};
pub(crate) const SHOTS: Cached = Cached {
    format: BinaryFormat::new("shot analysis cache", *b"RKSHOTS\0"),
    extension: "shots",
};

#[derive(Clone, Copy)]
pub(crate) struct Cached {
    format: BinaryFormat,
    extension: &'static str,
}

impl Cached {
    pub(crate) fn file(&self, folder: &Path, stamp: &SourceStamp) -> std::path::PathBuf {
        folder.join(stamp.cache_name(self.extension))
    }

    fn begin(&self, stamp: &SourceStamp, bytes: &mut Vec<u8>) {
        let mut out = Writer::new(bytes);
        self.format.write_header(&mut out);
        stamp.write(&mut out);
    }

    fn opened<'a>(&self, stamp: &SourceStamp, bytes: &'a [u8]) -> Result<Reader<'a>> {
        let mut input = Reader::new(bytes);
        self.format.read_header(&mut input)?;
        match stamp.matches_stored(&mut input)? {
            true => Ok(input),
            false => Err(Error::Stale),
        }
    }
}

pub(crate) fn stamp(path: &Path) -> Result<SourceStamp> {
    SourceStamp::read(path).map_err(|error| Error::Read {
        path: path.to_path_buf(),
        error,
    })
}

pub(crate) fn encode_hearing(stamp: &SourceStamp, hearing: &Hearing) -> Vec<u8> {
    let mut bytes = Vec::new();
    HEARING.begin(stamp, &mut bytes);
    let mut out = Writer::new(&mut bytes);
    out.put(&hearing.sample_rate);
    out.put(&hearing.channels);
    out.put(&nanos(hearing.duration));
    out.put(&hearing.loudness.energies().to_vec());
    out.put(&hearing.loudness.sample_peak);
    out.put(&hearing.loudness.true_peak);
    out.put(&hearing.levels.decibels().to_vec());
    out.put(&hearing.tempo.bpm);
    out.put(&times(&hearing.tempo.beats));
    out.put(&times(&hearing.tempo.onsets));
    bytes
}

pub(crate) fn decode_hearing(stamp: &SourceStamp, bytes: &[u8]) -> Result<Hearing> {
    let mut input = HEARING.opened(stamp, bytes)?;
    let sample_rate: u32 = input.get()?;
    let channels: u16 = input.get()?;
    let duration = Duration::from_nanos(input.get()?);
    let energies: Vec<f64> = input.get()?;
    let sample_peak: Option<f32> = input.get()?;
    let true_peak: Option<f32> = input.get()?;
    let levels: Vec<f32> = input.get()?;
    let bpm: Option<f32> = input.get()?;
    let beats: Vec<u64> = input.get()?;
    let onsets: Vec<u64> = input.get()?;
    input.finish()?;
    if sample_rate == 0 || channels == 0 {
        return Err(DecodeError::Malformed("a sound analysis without sound").into());
    }
    Ok(Hearing {
        sample_rate,
        channels,
        duration,
        loudness: Loudness::from_energies(energies, sample_peak, true_peak),
        levels: Levels::from_decibels(levels),
        tempo: Tempo {
            bpm,
            beats: beats.into_iter().map(Duration::from_nanos).collect(),
            onsets: onsets.into_iter().map(Duration::from_nanos).collect(),
        },
    })
}

pub(crate) fn encode_shots(stamp: &SourceStamp, shots: &Shots) -> Vec<u8> {
    let mut bytes = Vec::new();
    SHOTS.begin(stamp, &mut bytes);
    let mut out = Writer::new(&mut bytes);
    out.put(&shots.rate);
    out.put(&shots.frames);
    out.put(&shots.cuts);
    bytes
}

pub(crate) fn decode_shots(stamp: &SourceStamp, bytes: &[u8]) -> Result<Shots> {
    let mut input = SHOTS.opened(stamp, bytes)?;
    let rate: f64 = input.get()?;
    let frames: u64 = input.get()?;
    let cuts: Vec<u64> = input.get()?;
    input.finish()?;
    if !(rate.is_finite() && rate > 0.0) || cuts.iter().any(|cut| *cut >= frames) {
        return Err(DecodeError::Malformed("shots outside their video").into());
    }
    Ok(Shots { rate, frames, cuts })
}

fn nanos(duration: Duration) -> u64 {
    duration.as_nanos().min(u128::from(u64::MAX)) as u64
}

fn times(times: &[Duration]) -> Vec<u64> {
    times.iter().copied().map(nanos).collect()
}
