use std::rc::Rc;

use rikka_compositor_geometry::{Logical, Region};
use rikka_compositor_protocols::rikka_shadow_manager_v1::{self as manager, RikkaShadowManagerV1};
use rikka_compositor_protocols::rikka_shadow_v1::{self as shadow, RikkaShadowV1};
use rikka_compositor_surface::SurfaceId;

use super::host::ShadowHost;
use super::region::ShadowRegion;

pub(super) fn manager<S: ShadowHost>(
    state: &mut S,
    manager: RikkaShadowManagerV1,
    request: manager::Request,
) {
    let manager::Request::GetShadow { id, surface } = request else {
        return;
    };
    let Some(surface) = state.surfaces().lookup(&surface) else {
        return;
    };
    let casting = &mut state.shadow_casters().casting;
    if casting.contains_key(surface) {
        manager.post_error(manager::Error::ShadowExists);
        return;
    }
    casting.insert(surface, ());
    id.set_key(surface);
}

pub(super) fn request<S: ShadowHost>(
    state: &mut S,
    shadow: RikkaShadowV1,
    request: shadow::Request,
) {
    let shadow::Request::SetRegion { region } = request else {
        return;
    };
    let Some(surface) = shadow.key::<SurfaceId>() else {
        shadow.post_error(shadow::Error::SurfaceDestroyed);
        return;
    };
    let region = region
        .as_ref()
        .map(|region| state.surfaces().region(region));
    if !stage(state, surface, region) {
        shadow.post_error(shadow::Error::SurfaceDestroyed);
    }
}

pub(super) fn destroyed<S: ShadowHost>(state: &mut S, shadow: RikkaShadowV1) {
    let Some(surface) = shadow.key::<SurfaceId>() else {
        return;
    };
    state.shadow_casters().casting.remove(surface);
    stage(state, surface, None);
}

fn stage<S: ShadowHost>(
    state: &mut S,
    surface: SurfaceId,
    region: Option<Rc<Region<Logical>>>,
) -> bool {
    let surfaces = state.surfaces();
    if surfaces.get(surface).is_none() {
        return false;
    }
    surfaces.stage::<S, _>(surface, ShadowRegion(region));
    true
}
