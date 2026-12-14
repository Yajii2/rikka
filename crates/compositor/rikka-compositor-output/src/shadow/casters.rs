use rikka_compositor_surface::SurfaceId;
use slotmap::SecondaryMap;

#[derive(Debug, Default)]
pub struct ShadowCasters {
    pub(super) casting: SecondaryMap<SurfaceId, ()>,
}
