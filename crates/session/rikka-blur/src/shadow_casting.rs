use std::cell::RefCell;

use rikka_types::RoundedRect;
use rikka_wayland::Host;
use rikka_wayland_client::Route;
use rikka_wayland_client::rikka_shadow_manager_v1::RikkaShadowManagerV1;
use rikka_wayland_client::rikka_shadow_v1::RikkaShadowV1;
use rikka_wayland_client::wl_compositor::WlCompositor;
use rikka_wayland_client::wl_surface::WlSurface;

use crate::shape;

#[must_use]
#[derive(Debug)]
pub struct ShadowCasting {
    compositor: WlCompositor,
    manager: RikkaShadowManagerV1,
}

impl ShadowCasting {
    pub fn bind(host: &Host) -> Option<ShadowCasting> {
        let display = host.display();
        let compositor: WlCompositor = display.bind(1..=6).ok()?;
        let manager: RikkaShadowManagerV1 = display.bind_optional(1..=1)?;
        Some(ShadowCasting {
            compositor,
            manager,
        })
    }

    pub fn for_surface(&self, surface: &WlSurface) -> CastingSurface {
        CastingSurface {
            shadow: self.manager.via(&Route::discard()).get_shadow(surface),
            compositor: self.compositor.clone(),
            sent: RefCell::new(None),
        }
    }
}

impl Drop for ShadowCasting {
    fn drop(&mut self) {
        self.manager.destroy();
    }
}

#[must_use]
pub struct CastingSurface {
    shadow: RikkaShadowV1,
    compositor: WlCompositor,
    sent: RefCell<Option<Vec<RoundedRect>>>,
}

impl CastingSurface {
    pub fn set_region(&self, casters: &[RoundedRect]) {
        let mut sent = self.sent.borrow_mut();
        if sent.as_deref() == Some(casters) {
            return;
        }
        let kept = sent.get_or_insert_with(Vec::new);
        kept.clear();
        kept.extend_from_slice(casters);
        if casters.is_empty() {
            self.shadow.set_region(None);
            return;
        }
        let region = shape::region(&self.compositor, casters);
        self.shadow.set_region(Some(&region));
        region.destroy();
    }
}

impl Drop for CastingSurface {
    fn drop(&mut self) {
        self.shadow.destroy();
    }
}

impl std::fmt::Debug for CastingSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CastingSurface")
            .field("casters", &self.sent.borrow().as_ref().map(Vec::len))
            .finish_non_exhaustive()
    }
}
