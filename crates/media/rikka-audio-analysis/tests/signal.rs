use std::f32::consts::PI;

pub(crate) const RATE: u32 = 48_000;

pub(crate) fn amplitude(dbfs: f32) -> f32 {
    10f32.powf(dbfs / 20.0)
}

pub(crate) fn sine(seconds: f32, hz: f32, dbfs: f32, channels: usize) -> Vec<f32> {
    let level = amplitude(dbfs);
    let frames = (seconds * RATE as f32) as usize;
    (0..frames)
        .flat_map(|frame| {
            let value = level * (2.0 * PI * hz * frame as f32 / RATE as f32).sin();
            std::iter::repeat_n(value, channels)
        })
        .collect()
}

pub(crate) fn silence(seconds: f32, channels: usize) -> Vec<f32> {
    vec![0.0; (seconds * RATE as f32) as usize * channels]
}

pub(crate) fn clicks(seconds: f32, bpm: f32, rate: u32) -> Vec<f32> {
    let frames = (seconds * rate as f32) as usize;
    let spacing = 60.0 / bpm * rate as f32;
    let burst = rate as usize / 100;
    let mut noise = 0x2545_f491_u32;
    (0..frames)
        .map(|frame| {
            let into_beat = frame as f32 % spacing;
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            match (into_beat as usize) < burst {
                true => (noise as f32 / u32::MAX as f32 * 2.0 - 1.0) * 0.8,
                false => 0.0,
            }
        })
        .collect()
}

pub(crate) fn joined(parts: Vec<Vec<f32>>) -> Vec<f32> {
    parts.into_iter().flatten().collect()
}
