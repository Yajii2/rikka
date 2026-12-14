use std::rc::Rc;

use rikka_compositor_geometry::{Logical, Region};
use rikka_compositor_surface::{Cached, SurfaceId, Surfaces};

use super::host::ShadowHost;

#[derive(Debug)]
pub(super) struct ShadowRegion(pub(super) Option<Rc<Region<Logical>>>);

impl<S: ShadowHost> Cached<S> for ShadowRegion {
    fn applied(state: &mut S, surface: SurfaceId) {
        state.shadow_region_committed(surface);
    }
}

pub fn shadow_region(surfaces: &Surfaces, surface: SurfaceId) -> Option<&Region<Logical>> {
    surfaces
        .cached::<ShadowRegion>(surface)?
        .0
        .as_deref()
        .filter(|region| !region.is_empty())
}
