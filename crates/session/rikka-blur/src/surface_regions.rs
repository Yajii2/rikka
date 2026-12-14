use rikka_types::RoundedRect;

use crate::blurred_surface::BlurredSurface;
use crate::opaque_region::OpaqueRegion;
use crate::shadow_casting::CastingSurface;

#[derive(Debug, Default)]
pub struct SurfaceRegions {
    blurred: Option<BlurredSurface>,
    opaque_region: Option<OpaqueRegion>,
    casting: Option<CastingSurface>,
    blurs: bool,
    blur: Vec<RoundedRect>,
    opaque: Vec<RoundedRect>,
    casters: Vec<RoundedRect>,
}

impl SurfaceRegions {
    #[must_use]
    pub fn new(blurred: Option<BlurredSurface>, blurs: bool) -> Self {
        Self {
            blurred,
            blurs,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_opaque_region(mut self, opaque_region: Option<OpaqueRegion>) -> Self {
        self.opaque_region = opaque_region;
        self
    }

    #[must_use]
    pub fn with_casting(mut self, casting: Option<CastingSurface>) -> Self {
        self.casting = casting;
        self
    }

    pub fn set_regions(&mut self, blur: &[RoundedRect], opaque: &[RoundedRect]) {
        self.blur.clear();
        if self.blurs {
            self.blur.extend_from_slice(blur);
        }
        self.opaque.clear();
        self.opaque.extend_from_slice(opaque);
    }

    pub fn set_casters(&mut self, casters: &[RoundedRect]) {
        self.casters.clear();
        self.casters.extend_from_slice(casters);
    }

    pub fn apply(&self) {
        if let Some(blurred) = &self.blurred {
            blurred.set_region(&self.blur);
        }
        if let Some(opaque_region) = &self.opaque_region {
            opaque_region.set_region(&self.opaque, &self.blur);
        }
        if let Some(casting) = &self.casting {
            casting.set_region(&self.casters);
        }
    }

    pub fn set_blur(&mut self, blurs: bool, create: impl FnOnce() -> Option<BlurredSurface>) {
        self.blurs = blurs;
        if blurs && self.blurred.is_none() {
            self.blurred = create();
        }
    }
}
