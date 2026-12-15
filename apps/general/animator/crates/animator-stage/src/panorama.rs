use animator_panorama::{Rig, Stitcher, levelled};
use animator_sound::{Poses, Source};
use rikka_model::glam::{Mat4, Vec3};
use rikka_renderer::{Readback, Renderer};
use rikka_renderer_3d::{Camera, perspective_reversed_infinite};

use crate::recorder::Recorder;
use crate::render::{Framing, Viewpoint};
use crate::{Replica, StageError};

const TILE_READBACKS: usize = 4;

pub struct PanoramaRecorder {
    recorder: Recorder,
    stitcher: Stitcher,
    readbacks: Vec<Readback>,
}

#[derive(Clone, Copy, Debug)]
struct Lens {
    levelled: Mat4,
    projection: Mat4,
    centre: Vec3,
}

impl Lens {
    fn of(shot: Camera, field: f32) -> Lens {
        let levelled = levelled(shot.view);
        Lens {
            levelled,
            projection: perspective_reversed_infinite(field, 1.0, shot.near()),
            centre: levelled.inverse().w_axis.truncate(),
        }
    }

    fn camera(&self, view: Mat4) -> Camera {
        Camera {
            view,
            projection: self.projection,
        }
    }

    fn metering(&self) -> Viewpoint {
        Viewpoint {
            camera: self.camera(self.levelled),
            framing: Framing::Panorama {
                centre: self.centre,
            },
        }
    }
}

impl PanoramaRecorder {
    pub fn open(replica: Replica, renderer: Renderer, rig: Rig) -> Result<Self, StageError> {
        let mut recorder = Recorder::open(replica, renderer, rig.tile_size())?;
        let readbacks = (0..TILE_READBACKS).map(|_| recorder.readback()).collect();
        Ok(Self {
            recorder,
            stitcher: Stitcher::new(rig),
            readbacks,
        })
    }

    pub fn renderer(&self) -> &Renderer {
        self.recorder.renderer()
    }

    pub fn render_frame(
        &mut self,
        time: f32,
        anchors: &[Source],
        into: &mut Vec<u8>,
    ) -> Result<Poses, StageError> {
        let field = self.stitcher.rig().field();
        self.recorder.settle(time, |recorder, renders| {
            let shown = recorder.pose(time);
            let lens = Lens::of(recorder.shot_camera(time), field);
            recorder.render_view(lens.metering(), time, renders)?;
            Ok(shown)
        })?;
        let lens = Lens::of(self.recorder.shot_camera(time), field);
        let mut frame = self.recorder.compose(lens.metering(), time);
        frame.hold_exposure();
        let tiles = self.stitcher.rig().tiles().len();
        for index in 0..tiles {
            let view = self.stitcher.rig().tiles()[index].view(lens.levelled);
            frame.camera(lens.camera(view));
            if let Some(developed) = index.checked_sub(TILE_READBACKS) {
                self.develop(developed)?;
            }
            self.recorder
                .draw(&frame, &mut self.readbacks[index % TILE_READBACKS])?;
        }
        for index in tiles.saturating_sub(TILE_READBACKS)..tiles {
            self.develop(index)?;
        }
        self.stitcher.finish(into);
        Ok(self.poses(time, anchors))
    }

    pub fn poses(&mut self, time: f32, anchors: &[Source]) -> Poses {
        let view = levelled(self.recorder.listener(time, anchors));
        self.recorder.hear(anchors, view, time)
    }

    fn develop(&mut self, index: usize) -> Result<(), StageError> {
        let readback = &mut self.readbacks[index % TILE_READBACKS];
        self.recorder.read_back(readback)?;
        self.stitcher.add(index, readback.pixels());
        Ok(())
    }
}

impl std::fmt::Debug for PanoramaRecorder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PanoramaRecorder")
            .field("recorder", &self.recorder)
            .field("rig", self.stitcher.rig())
            .finish_non_exhaustive()
    }
}
