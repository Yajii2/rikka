use rikka_types::{Color, Mica};

use crate::spec::ThemeSpec;
use crate::theme::Theme;
use crate::tone;
use crate::translucency::Translucency;
use crate::variant::Variant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicaKind {
    Base,
    Alt,
}

impl MicaKind {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            MicaKind::Base => "base",
            MicaKind::Alt => "alt",
        }
    }
}

struct Recipe {
    fallback: u32,
    tint_opacity: f32,
    luminosity_opacity: f32,
}

const BASE_DARK: Recipe = Recipe {
    fallback: 0x202020,
    tint_opacity: 0.8,
    luminosity_opacity: 1.0,
};

const BASE_LIGHT: Recipe = Recipe {
    fallback: 0xF3F3F3,
    tint_opacity: 0.5,
    luminosity_opacity: 1.0,
};

const ALT_DARK: Recipe = Recipe {
    fallback: 0x0A0A0A,
    tint_opacity: 0.0,
    luminosity_opacity: 1.0,
};

const ALT_LIGHT: Recipe = Recipe {
    fallback: 0xDADADA,
    tint_opacity: 0.5,
    luminosity_opacity: 1.0,
};

const DARK_LAYER_OPACITY: f32 = 0.20;

const LIGHT_LAYER_OPACITY: f32 = 0.24;

const fn recipe(kind: MicaKind, variant: Variant) -> &'static Recipe {
    match (kind, variant) {
        (MicaKind::Base, Variant::Dark) => &BASE_DARK,
        (MicaKind::Base, Variant::Light) => &BASE_LIGHT,
        (MicaKind::Alt, Variant::Dark) => &ALT_DARK,
        (MicaKind::Alt, Variant::Light) => &ALT_LIGHT,
    }
}

const fn layer_opacity(variant: Variant) -> f32 {
    match variant {
        Variant::Dark => DARK_LAYER_OPACITY,
        Variant::Light => LIGHT_LAYER_OPACITY,
    }
}

pub(crate) fn material(kind: MicaKind, variant: Variant, background: Color) -> Mica {
    let recipe = recipe(kind, variant);
    Mica::new(tint(kind, variant, background))
        .with_tint_opacity(recipe.tint_opacity)
        .with_luminosity_opacity(recipe.luminosity_opacity)
}

fn tint(kind: MicaKind, variant: Variant, background: Color) -> Color {
    match kind {
        MicaKind::Base => background,
        MicaKind::Alt => {
            let base = Color::hex(recipe(MicaKind::Base, variant).fallback);
            let alt = Color::hex(recipe(MicaKind::Alt, variant).fallback);
            let deeper = tone::measure(alt) - tone::measure(base);
            tone::retoned(background, tone::measure(background) + deeper)
        }
    }
}

impl ThemeSpec {
    #[must_use]
    pub fn mica(mut self, kind: MicaKind) -> ThemeSpec {
        self.opacity = self.opacity.min(layer_opacity(self.variant));
        self.lens = None;
        self.mica = Some(kind);
        self
    }
}

impl Theme {
    pub fn mica(self, kind: MicaKind) -> Theme {
        let variant = self.variant();
        let opacity = self.translucency().opacity().min(layer_opacity(variant));
        let material = material(kind, variant, self.opaque_palette().background);
        let outline = self.opaque_palette().outline;
        self.glazed(
            Translucency::new(opacity).with_mica(Some(material)),
            outline,
        )
    }
}
