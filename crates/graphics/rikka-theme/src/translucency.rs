use rikka_types::{Color, Lens, Mica};

use crate::palette::Palette;

const GROUND: f32 = 1.0;
const SURFACE: f32 = 0.88;
const VARIANT: f32 = 0.80;
const SELECTION: f32 = 0.55;
const OUTLINE: f32 = 0.50;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Material {
    Frost,
    Lens(Lens),
    Mica(Mica),
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct Translucency {
    opacity: f32,
    blur: Option<f32>,
    material: Material,
}

impl Translucency {
    pub const MAX_BLUR: f32 = 128.0;

    pub const SCRIM_BLUR: f32 = 32.0;

    pub const fn opaque() -> Translucency {
        Translucency {
            opacity: 1.0,
            blur: None,
            material: Material::Frost,
        }
    }

    pub fn new(opacity: f32) -> Translucency {
        Translucency {
            opacity: opacity.clamp(0.0, 1.0),
            ..Translucency::opaque()
        }
    }

    pub fn with_blur(mut self, radius: f32) -> Translucency {
        self.blur = Some(radius.clamp(0.0, Translucency::MAX_BLUR));
        self
    }

    pub fn with_lens(mut self, lens: Option<Lens>) -> Translucency {
        match lens {
            Some(lens) => self.material = Material::Lens(lens),
            None if matches!(self.material, Material::Lens(_)) => self.material = Material::Frost,
            None => {}
        }
        self
    }

    pub fn with_mica(mut self, mica: Option<Mica>) -> Translucency {
        match mica {
            Some(mica) => self.material = Material::Mica(mica),
            None if matches!(self.material, Material::Mica(_)) => self.material = Material::Frost,
            None => {}
        }
        self
    }

    pub fn combine(self, session: Translucency) -> Translucency {
        let opacity = match (self.material, session.blur) {
            (Material::Mica(_), None) => 1.0,
            _ => self.opacity * session.opacity,
        };
        Translucency {
            opacity,
            blur: session.blur,
            material: self.material,
        }
    }

    #[must_use]
    pub fn opacity(self) -> f32 {
        self.opacity
    }

    #[must_use]
    pub fn is_translucent(self) -> bool {
        self.opacity < 1.0
    }

    #[must_use]
    pub fn blur_radius(self) -> Option<f32> {
        let radius = match self.material {
            Material::Mica(_) => self.blur.map(|_| Mica::BLUR_RADIUS),
            Material::Frost | Material::Lens(_) => self.blur.filter(|radius| *radius > 0.0),
        };
        radius.filter(|_| self.is_translucent())
    }

    #[must_use]
    pub fn lens(self) -> Option<Lens> {
        self.declared_lens()
            .filter(|_| self.blur_radius().is_some())
    }

    #[must_use]
    pub fn declared_lens(self) -> Option<Lens> {
        match self.material {
            Material::Lens(lens) => Some(lens),
            Material::Frost | Material::Mica(_) => None,
        }
    }

    #[must_use]
    pub fn mica(self) -> Option<Mica> {
        self.declared_mica()
            .filter(|_| self.blur_radius().is_some())
    }

    #[must_use]
    pub fn declared_mica(self) -> Option<Mica> {
        match self.material {
            Material::Mica(mica) => Some(mica),
            Material::Frost | Material::Lens(_) => None,
        }
    }

    pub(crate) fn derive(self, palette: Palette) -> Palette {
        if !self.is_translucent() {
            return palette;
        }
        Palette {
            background: self.fade(palette.background, GROUND),
            surface: self.fade(palette.surface, SURFACE),
            surface_variant: self.fade(palette.surface_variant, VARIANT),
            selection: self.fade(palette.selection, SELECTION),
            outline: self.fade(palette.outline, OUTLINE),
            ..palette
        }
    }

    fn fade(self, color: Color, share: f32) -> Color {
        color.scale_alpha(1.0 - (1.0 - self.opacity) * share)
    }
}
