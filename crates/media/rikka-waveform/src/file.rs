use std::path::Path;

use rikka_file_format::{BinaryFormat, DecodeError, Reader, SourceStamp, Writer};

use crate::error::{Error, Result};
use crate::peaks::{BASE, Bucket, Peaks};

const FORMAT: BinaryFormat = BinaryFormat::new("waveform cache", *b"RKPEAKS\0");
const BUCKET_BYTES: usize = 6;

pub(crate) const EXTENSION: &str = "peaks";

pub(crate) fn stamp(path: &Path) -> Result<SourceStamp> {
    SourceStamp::read(path).map_err(|error| Error::Read {
        path: path.to_path_buf(),
        error,
    })
}

#[must_use]
pub(crate) fn encode(stamp: &SourceStamp, peaks: &Peaks) -> Vec<u8> {
    let path = stamp.path().as_os_str().as_encoded_bytes();
    let base = peaks.base();
    let mut bytes =
        Vec::with_capacity(BinaryFormat::HEADER_LEN + 64 + path.len() + base.len() * BUCKET_BYTES);
    let mut out = Writer::new(&mut bytes);
    FORMAT.write_header(&mut out);
    stamp.write(&mut out);
    out.put(&peaks.rate());
    out.put(&peaks.channels());
    out.put(&peaks.frames());
    out.put(&(BASE as u32));
    out.count64(base.len());
    for bucket in base {
        out.put(&bucket.low);
        out.put(&bucket.high);
        out.put(&bucket.rms);
    }
    bytes
}

pub(crate) fn decode(stamp: &SourceStamp, bytes: &[u8]) -> Result<Peaks> {
    let mut input = Reader::new(bytes);
    FORMAT.read_header(&mut input)?;
    if !stamp.matches_stored(&mut input)? {
        return Err(Error::Stale);
    }
    let rate: u32 = input.get()?;
    let channels: u16 = input.get()?;
    let frames: u64 = input.get()?;
    let base = u64::from(input.get::<u32>()?);
    let count = input.count64(BUCKET_BYTES)?;
    if base != BASE
        || channels == 0
        || rate == 0
        || frames.div_ceil(BASE).checked_mul(u64::from(channels)) != Some(count as u64)
    {
        return Err(Error::Malformed);
    }
    let buckets = (0..count)
        .map(|_| {
            Ok(Bucket {
                low: input.get()?,
                high: input.get()?,
                rms: input.get()?,
            })
        })
        .collect::<Result<Vec<_>, DecodeError>>()?;
    input.finish()?;
    Ok(Peaks::from_base(rate, channels, frames, buckets))
}
