use rikka_types::Color;

use crate::colors::Role;
use crate::spec::ThemeSpec;
use crate::tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccentPreset {
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    Slate,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 9] = [
        AccentPreset::Blue,
        AccentPreset::Teal,
        AccentPreset::Green,
        AccentPreset::Yellow,
        AccentPreset::Orange,
        AccentPreset::Red,
        AccentPreset::Pink,
        AccentPreset::Purple,
        AccentPreset::Slate,
    ];

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            AccentPreset::Blue => "blue",
            AccentPreset::Teal => "teal",
            AccentPreset::Green => "green",
            AccentPreset::Yellow => "yellow",
            AccentPreset::Orange => "orange",
            AccentPreset::Red => "red",
            AccentPreset::Pink => "pink",
            AccentPreset::Purple => "purple",
            AccentPreset::Slate => "slate",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<AccentPreset> {
        Self::ALL.into_iter().find(|preset| preset.slug() == slug)
    }

    #[must_use]
    pub fn color(self) -> Color {
        Color::hex(match self {
            AccentPreset::Blue => 0x3584e4,
            AccentPreset::Teal => 0x2190a4,
            AccentPreset::Green => 0x3a944a,
            AccentPreset::Yellow => 0xc88800,
            AccentPreset::Orange => 0xed5b00,
            AccentPreset::Red => 0xe62d42,
            AccentPreset::Pink => 0xd56199,
            AccentPreset::Purple => 0x9141ac,
            AccentPreset::Slate => 0x6f8396,
        })
    }

    #[must_use]
    pub fn fitted(self, theme_accent: Color) -> Color {
        tone::shifted(self.color(), tone::measure(theme_accent), |chroma| chroma)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Accent {
    #[default]
    Theme,
    Preset(AccentPreset),
    Custom(Color),
}

impl Accent {
    #[must_use]
    pub fn parse(setting: &str) -> Option<Accent> {
        if setting.is_empty() {
            return Some(Accent::Theme);
        }
        AccentPreset::from_slug(setting)
            .map(Accent::Preset)
            .or_else(|| {
                Color::parse_hex(setting).map(|color| Accent::Custom(color.with_alpha(1.0)))
            })
    }

    #[must_use]
    pub fn to_setting(self) -> String {
        match self {
            Accent::Theme => String::new(),
            Accent::Preset(preset) => preset.slug().to_owned(),
            Accent::Custom(color) => color.to_hex(),
        }
    }

    #[must_use]
    pub fn on(self, theme_accent: Color) -> Color {
        match self {
            Accent::Theme => theme_accent,
            Accent::Preset(preset) => preset.fitted(theme_accent),
            Accent::Custom(color) => color,
        }
    }
}

impl ThemeSpec {
    #[must_use]
    pub fn accented(mut self, accent: Accent) -> ThemeSpec {
        let worn = self.colors.accent();
        let chosen = accent.on(worn);
        if chosen == worn {
            return self;
        }
        if self.colors.get(Role::Cursor) == Some(worn) {
            self.colors.derive(Role::Cursor);
        }
        self.colors.set(Role::Accent, chosen);
        self
    }
}
