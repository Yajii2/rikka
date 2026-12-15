use glam::Vec3;

use crate::quantum::{Glide, split};
use crate::voice::{Input, SpatialPlacement};

pub const AMBISONIC_CHANNELS: usize = 4;

#[derive(Clone, Debug)]
pub struct AmbisonicVoice {
    phase: usize,
    started: bool,
    gains: Glide<AMBISONIC_CHANNELS>,
}

impl AmbisonicVoice {
    #[must_use]
    pub fn new() -> AmbisonicVoice {
        AmbisonicVoice {
            phase: 0,
            started: false,
            gains: Glide::SILENT,
        }
    }

    pub fn reset(&mut self) {
        *self = AmbisonicVoice::new();
    }

    pub fn mix(&mut self, input: Input<'_>, output: &mut [f32], placement: &SpatialPlacement) {
        let frames = input.check_output(output, AMBISONIC_CHANNELS);
        let target = encode(placement);
        let AmbisonicVoice {
            phase,
            started,
            gains,
        } = self;
        split(phase, frames, |segment| {
            if segment.begins_quantum() {
                gains.retarget(target, !*started);
                *started = true;
            }
            for (frame, phase) in segment.frames() {
                let sample = input.mono(frame);
                let gains = gains.at(phase);
                let at = frame * AMBISONIC_CHANNELS;
                for (out, gain) in output[at..at + AMBISONIC_CHANNELS].iter_mut().zip(gains) {
                    *out += gain * sample;
                }
            }
        });
    }
}

impl Default for AmbisonicVoice {
    fn default() -> AmbisonicVoice {
        AmbisonicVoice::new()
    }
}

fn encode(placement: &SpatialPlacement) -> [f32; AMBISONIC_CHANNELS] {
    let level = placement.gain * placement.attenuation.gain(placement.position.length());
    let source = placement.position.try_normalize().unwrap_or(Vec3::NEG_Z);
    [
        level,
        -source.x * level,
        source.y * level,
        -source.z * level,
    ]
}
