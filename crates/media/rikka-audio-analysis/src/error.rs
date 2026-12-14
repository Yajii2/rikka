#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sound needs at least one channel")]
    NoChannels,

    #[error("sample rate {0} Hz is outside 8000–768000 Hz")]
    SampleRate(u32),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub(crate) const RATES: std::ops::RangeInclusive<u32> = 8_000..=768_000;

pub(crate) fn checked(channels: u16, sample_rate: u32) -> Result<()> {
    if channels == 0 {
        return Err(Error::NoChannels);
    }
    if !RATES.contains(&sample_rate) {
        return Err(Error::SampleRate(sample_rate));
    }
    Ok(())
}
