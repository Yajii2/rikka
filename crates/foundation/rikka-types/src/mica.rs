use crate::color::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct Mica {
    tint: Color,
    tint_opacity: f32,
    luminosity_opacity: f32,
}

impl Mica {
    pub const BLUR_RADIUS: f32 = 120.0;

    pub fn new(tint: Color) -> Mica {
        Mica {
            tint: tint.with_alpha(1.0),
            tint_opacity: 1.0,
            luminosity_opacity: 1.0,
        }
    }

    pub fn with_tint_opacity(mut self, opacity: f32) -> Mica {
        self.tint_opacity = opacity.clamp(0.0, 1.0);
        self
    }

    pub fn with_luminosity_opacity(mut self, opacity: f32) -> Mica {
        self.luminosity_opacity = opacity.clamp(0.0, 1.0);
        self
    }

    pub fn tint(self) -> Color {
        self.tint
    }

    #[must_use]
    pub fn tint_opacity(self) -> f32 {
        self.tint_opacity
    }

    #[must_use]
    pub fn luminosity_opacity(self) -> f32 {
        self.luminosity_opacity
    }
}
