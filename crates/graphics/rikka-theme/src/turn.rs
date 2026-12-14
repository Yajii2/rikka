use rikka_material_color::Hct;
use rikka_types::Color;

use crate::colors::{Role, ThemeColors};
use crate::legibility::Contrast;
use crate::overrides::{ColorKey, Overrides};
use crate::spec::ThemeSpec;
use crate::terminal::TerminalColor;
use crate::tone;
use crate::variant::Variant;

const NEUTRAL_BELOW_CHROMA: f64 = 16.0;
const DARK_HUE_TONE: f32 = 80.0;
const LIGHT_HUE_TONE: f32 = 40.0;

struct Turn {
    variant: Variant,
    base: Color,
}

impl ThemeSpec {
    #[must_use]
    pub fn turned(mut self, variant: Variant) -> ThemeSpec {
        if self.variant == variant {
            return self;
        }
        let base = mirrored(self.colors.base());
        let turn = Turn { variant, base };
        let mut colors = ThemeColors::new(base, turn.ink(self.colors.accent()));
        for (role, color) in self.colors.declared() {
            let turned = match role {
                Role::Base | Role::Accent => continue,
                Role::Surface | Role::Overlay | Role::Border => mirrored(color),
                _ => turn.ink(color),
            };
            colors.set(role, turned);
        }
        self.colors = colors;
        self.terminal = turned_all(&self.terminal, |color, value| match color {
            TerminalColor::Background
            | TerminalColor::SelectionBackground
            | TerminalColor::CursorText => mirrored(value),
            _ => turn.ink(value),
        });
        self.syntax = turned_all(&self.syntax, |_, value| turn.ink(value));
        self.editor = turned_all(&self.editor, |color, value| {
            match color.is_mark() || value.a < 1.0 {
                true => turn.ink(value),
                false => mirrored(value),
            }
        });
        self.variant = variant;
        self
    }
}

impl Turn {
    fn ink(&self, color: Color) -> Color {
        let own = tone::measure(color);
        let neutral = Hct::of(tone::rgb(color)).chroma() < NEUTRAL_BELOW_CHROMA;
        let target = match (neutral, self.variant) {
            (true, _) => 100.0 - own,
            (false, Variant::Light) => own + LIGHT_HUE_TONE - DARK_HUE_TONE,
            (false, Variant::Dark) => own + DARK_HUE_TONE - LIGHT_HUE_TONE,
        };
        tone::legible(
            self.base,
            target,
            self.variant,
            Contrast::Body.ratio(),
            |target| tone::shifted(color, target, |chroma| chroma),
        )
    }
}

fn mirrored(color: Color) -> Color {
    tone::shifted(color, 100.0 - tone::measure(color), |chroma| chroma)
}

fn turned_all<K: ColorKey>(
    overrides: &Overrides<K>,
    turn: impl Fn(K, Color) -> Color,
) -> Overrides<K> {
    overrides
        .iter()
        .map(|(key, color)| (key, turn(key, color)))
        .collect()
}
