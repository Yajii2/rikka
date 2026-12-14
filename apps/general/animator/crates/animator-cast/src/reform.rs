use std::sync::Arc;

use animator_motion::{Mode, MotionBake, Take, Target};
use rikka_model::Model;

use crate::playback::{Eye, Performer};

#[derive(Clone, Copy, Debug)]
pub struct Reforming<'a> {
    pub model: &'a Arc<Model>,
    pub performer: Performer<'a>,
    pub eye: &'a Eye,
    pub bake: Option<&'a MotionBake>,
}

pub fn reformed(take: &Take, mode: Mode, reforming: Reforming<'_>) -> Option<Take> {
    let Reforming {
        model,
        performer,
        eye,
        bake,
    } = reforming;
    let body = performer.body?;
    let target = Target {
        model,
        body: Some(body),
        faces: performer.faces,
    };
    if take.is_keyed_for(mode, target) {
        return None;
    }
    match mode {
        Mode::Easy => Some(take.to_muscles(target)),
        Mode::Detail => {
            let human = take.human.as_ref()?;
            Some(match bake {
                Some(bake) => take.to_bones(model, body, bake),
                None => {
                    let bake = MotionBake::new(
                        Arc::clone(body),
                        performer.physique.cloned(),
                        human,
                        |frame| eye.at(frame),
                    );
                    take.to_bones(model, body, &bake)
                }
            })
        }
    }
}
