use rikka_mmd::{VmdBoneFrame, VmdInterpolation};
use rikka_model_core::Transform;
use rikka_model_core::bake::{self, Sample, Subdivision};

const SEED_STRIDE: usize = 4;

#[must_use]
pub fn reduced<V: Sample>(samples: &[V]) -> Vec<(u32, V)> {
    let Some(last) = samples.len().checked_sub(1) else {
        return Vec::new();
    };
    let seeds = (0..=last)
        .step_by(SEED_STRIDE)
        .chain([last])
        .map(|frame| frame as f64)
        .collect();
    bake::adaptive(seeds, Subdivision::Grid { step: 1.0 }, |at| {
        samples[at as usize].clone()
    })
    .into_iter()
    .map(|(at, value)| (at as u32, value))
    .collect()
}

#[must_use]
pub fn moves(samples: &[Transform], rest: Transform) -> bool {
    samples
        .iter()
        .any(|sample| sample.strays(&rest, &rest, 0.0))
}

#[must_use]
pub fn offset(rest: Transform, local: Transform) -> Transform {
    Transform {
        translation: local.translation - rest.translation,
        rotation: (rest.rotation.inverse() * local.rotation).normalize(),
        scale: local.scale,
    }
}

#[must_use]
pub fn bone_keys(bone: &str, offsets: &[Transform]) -> Vec<VmdBoneFrame> {
    if !moves(offsets, Transform::IDENTITY) {
        return Vec::new();
    }
    reduced(offsets)
        .into_iter()
        .map(|(frame, value)| VmdBoneFrame {
            bone: bone.to_owned(),
            frame,
            translation: value.translation,
            rotation: value.rotation,
            interpolation: VmdInterpolation::default(),
            physics_off: false,
        })
        .collect()
}
