use std::sync::Arc;

use rikka_model_core::Instance;
use rikka_physics_cloth::Cloth;
use rikka_physics_tailor::Preset;

use crate::support::sample;

const STANDING_STEPS: u32 = 90;
const HUNG: f32 = 0.03;
const KEPT: f32 = 0.01;

#[test]
fn ties_and_long_hair_hang_while_skirts_keep_their_shape() {
    let model = sample::miku();
    let asset = sample::asset(&model);
    for preset in [Preset::Ribbon, Preset::LongHair, Preset::Skirt] {
        assert!(
            asset.pieces.iter().any(|piece| piece.preset == preset),
            "the sample has no {} piece",
            preset.name()
        );
    }
    let mut cloth = crate::support::cloth(Cloth::builder());
    let figure = cloth.add_figure(Arc::clone(&asset)).expect("the figure");
    let standing = Instance::new(Arc::clone(&model));
    for step in 0..STANDING_STEPS {
        crate::support::step(&mut cloth, figure, &standing, step);
    }
    let positions = crate::support::positions(&mut cloth, figure);
    let mut first = 0;
    let mut failures = Vec::new();
    for piece in &asset.pieces {
        let own = &positions[first..first + piece.particles.len()];
        first += piece.particles.len();
        let moved: Vec<f32> = piece
            .particles
            .iter()
            .zip(own)
            .filter(|(particle, _)| !particle.pinned)
            .map(|(particle, position)| particle.rest.distance(*position))
            .collect();
        let mean = moved.iter().sum::<f32>() / moved.len().max(1) as f32;
        println!(
            "{} ({}): {:.1} mm from its modelled shape",
            piece.name,
            piece.preset.name(),
            mean * 1000.0
        );
        match piece.preset {
            Preset::Ribbon | Preset::LongHair if mean < HUNG => failures.push(format!(
                "{} kept its modelled shape ({:.1} mm) instead of hanging",
                piece.name,
                mean * 1000.0
            )),
            Preset::Skirt if mean > KEPT => failures.push(format!(
                "{} sagged {:.1} mm out of its modelled shape",
                piece.name,
                mean * 1000.0
            )),
            _ => {}
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
