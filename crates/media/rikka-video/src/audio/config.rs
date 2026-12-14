use crate::audio::AudioCodec;
use crate::encode::{EncodeSpeed, RateControl};

const AMBISONIC_CHANNELS: u16 = 4;
const HEAD_LOCKED_CHANNELS: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundField {
    Speakers,
    FirstOrderAmbisonics { head_locked_stereo: bool },
}

#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct AudioConfig {
    sample_rate: u32,
    channels: u16,
    field: SoundField,
    codec: AudioCodec,
    rate: RateControl,
    bits_per_sample: Option<u32>,
    speed: EncodeSpeed,
}

impl AudioConfig {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            sample_rate,
            channels,
            field: SoundField::Speakers,
            codec: AudioCodec::Aac,
            rate: RateControl::Default,
            bits_per_sample: None,
            speed: EncodeSpeed::default(),
        }
    }

    pub fn ambisonic(sample_rate: u32, head_locked_stereo: bool) -> Self {
        let head_locked = match head_locked_stereo {
            true => HEAD_LOCKED_CHANNELS,
            false => 0,
        };
        Self {
            field: SoundField::FirstOrderAmbisonics { head_locked_stereo },
            ..Self::new(sample_rate, AMBISONIC_CHANNELS + head_locked).codec(AudioCodec::Opus)
        }
    }

    pub fn codec(mut self, codec: AudioCodec) -> Self {
        self.codec = codec;
        self
    }

    pub fn rate(mut self, rate: RateControl) -> Self {
        self.rate = rate;
        self
    }

    pub fn bitrate(self, bits_per_second: u64) -> Self {
        self.rate(RateControl::Bitrate(bits_per_second))
    }

    pub fn quality(self, quality: u8) -> Self {
        self.rate(RateControl::Quality(quality))
    }

    pub fn bits_per_sample(mut self, bits: u32) -> Self {
        self.bits_per_sample = Some(bits);
        self
    }

    pub fn speed(mut self, speed: EncodeSpeed) -> Self {
        self.speed = speed;
        self
    }

    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub(crate) fn sound_field(&self) -> SoundField {
        self.field
    }

    #[must_use]
    pub fn encoded_as(&self) -> AudioCodec {
        self.codec
    }

    pub(crate) fn rate_control(&self) -> RateControl {
        self.rate
    }

    pub(crate) fn depth(&self) -> Option<u32> {
        self.bits_per_sample
    }

    pub(crate) fn pace(&self) -> EncodeSpeed {
        self.speed
    }
}
