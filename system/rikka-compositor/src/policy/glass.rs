use rikka_theme::Translucency;
use rikka_types::{Lens, Mica};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Glass {
    radius: f32,
    lens: Option<Lens>,
    mica: Option<Mica>,
}

impl Glass {
    pub(crate) fn new(blur: Option<f32>, lens: Option<Lens>, mica: Option<Mica>) -> Glass {
        let Some(radius) = blur else {
            return Glass::none();
        };
        match mica {
            Some(_) => Glass {
                radius: Mica::BLUR_RADIUS,
                lens: None,
                mica,
            },
            None => Glass {
                radius,
                lens: lens.filter(|_| radius > 0.0),
                mica: None,
            },
        }
    }

    pub(crate) fn none() -> Glass {
        Glass::default()
    }

    pub(crate) fn scrim() -> Glass {
        Glass {
            radius: Translucency::SCRIM_BLUR,
            lens: None,
            mica: None,
        }
    }

    pub(crate) fn draws(&self) -> bool {
        self.radius > 0.0 || self.lens.is_some()
    }

    pub(crate) fn radius(&self) -> f32 {
        self.radius * self.lens.map_or(1.0, Lens::frost)
    }

    pub(crate) fn lens(&self, scale: f32) -> Option<Lens> {
        Some(self.lens?.scaled(scale))
    }

    pub(crate) fn mica(&self) -> Option<Mica> {
        self.mica
    }
}
