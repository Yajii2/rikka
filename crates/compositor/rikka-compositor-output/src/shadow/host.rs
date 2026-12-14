use rikka_compositor_surface::{SurfaceHost, SurfaceId};

use super::casters::ShadowCasters;

pub trait ShadowHost: SurfaceHost {
    fn shadow_casters(&mut self) -> &mut ShadowCasters;

    fn shadow_region_committed(&mut self, _surface: SurfaceId) {}
}
