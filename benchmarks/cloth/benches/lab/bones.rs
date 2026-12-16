use std::sync::Arc;

use glam::Vec3;
use rikka_physics_bones::{BoneDynamics, BoneRig, Environment};
use rikka_physics_tailor::{ClothAsset, Wind};

use crate::body::{palettes, targets};
use crate::piece_ranges;
use crate::stage::Stage;

#[derive(Clone, Copy, Default)]
struct Away {
    sum: f64,
    most: f32,
    seen: u64,
}

pub(crate) struct BoneReference {
    stage: Stage,
    asset: Arc<ClothAsset>,
    gravity: Vec3,
    dynamics: BoneDynamics,
    pieces: Vec<Away>,
    fresh: bool,
}

impl BoneReference {
    pub(crate) fn new(
        stage: Stage,
        asset: Arc<ClothAsset>,
        rate: f32,
        gravity: Vec3,
    ) -> BoneReference {
        let rig = Arc::new(BoneRig::from_model(&stage.model, &stage.anatomy));
        println!("bone rig: {:?} {:?}", rig.source(), rig.counts());
        let dynamics = BoneDynamics::new(rig, rate).expect("bone dynamics");
        BoneReference {
            stage,
            pieces: vec![Away::default(); asset.pieces.len()],
            asset,
            gravity,
            dynamics,
            fresh: true,
        }
    }

    pub(crate) fn observe(
        &mut self,
        time: f32,
        clock: f64,
        homing: Option<f32>,
        animated: &[Vec3],
    ) {
        self.stage.pose(time);
        if let Some(share) = homing {
            self.stage.go_home(share);
        }
        if self.fresh {
            self.dynamics
                .reset(&mut self.stage.instance)
                .expect("a bone reset");
            self.fresh = false;
        }
        self.dynamics
            .step(
                &mut self.stage.instance,
                &Environment {
                    gravity: self.gravity,
                    wind: Wind::CALM,
                    clock,
                    held: &[],
                },
            )
            .expect("a bone step");
        let asset = &self.asset;
        let swung = targets(asset, &palettes(asset, &self.stage.instance));
        for ((piece, range), totals) in piece_ranges(asset).zip(&mut self.pieces) {
            for (particle, at) in piece.particles.iter().zip(range) {
                if particle.pinned {
                    continue;
                }
                let away = swung[at].distance(animated[at]);
                totals.sum += f64::from(away);
                totals.most = totals.most.max(away);
                totals.seen += 1;
            }
        }
    }

    pub(crate) fn report(&self) {
        println!("\npiece                     bone physics away from the animation mean/most mm");
        for (piece, totals) in self.asset.pieces.iter().zip(&self.pieces) {
            println!(
                "{:<25} {:>7.1} / {:<7.1}",
                piece.name.chars().take(25).collect::<String>(),
                totals.sum / totals.seen.max(1) as f64 * 1000.0,
                totals.most * 1000.0,
            );
        }
    }
}
