use rikka_theme::{
    Contrast, EditorColor, Overrides, Role, TerminalColor, ThemeColors, ThemeSpec, Token, Variant,
};
use rikka_types::Color;

use crate::import::error::{Error, Result};

#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub name: String,
    pub author: Option<String>,
    pub variant: Variant,
    pub colors: ThemeColors,
    pub terminal: Overrides<TerminalColor>,
    pub syntax: Overrides<Token>,
    pub editor: Overrides<EditorColor>,
}

impl Imported {
    pub(crate) fn new(name: impl Into<String>, base: Color, accent: Color) -> Self {
        Self {
            name: name.into(),
            author: None,
            variant: Variant::of_ground(base),
            colors: ThemeColors::new(base, accent),
            terminal: Overrides::new(),
            syntax: Overrides::new(),
            editor: Overrides::new(),
        }
    }

    pub fn spec(self, slug: impl Into<String>) -> rikka_theme::Result<ThemeSpec> {
        let mut spec = ThemeSpec::new(self.name, slug, self.variant, self.colors)?;
        spec.author = self.author;
        spec.terminal = self.terminal;
        spec.syntax = self.syntax;
        spec.editor = self.editor;
        Ok(spec)
    }

    pub(crate) fn role(&mut self, role: Role, color: Option<Color>) {
        if let Some(color) = color {
            self.colors.set(role, color);
        }
    }

    pub(crate) fn ink(&mut self, role: Role, color: Option<Color>) {
        let base = self.colors.base();
        self.role(
            role,
            color.filter(|color| base.contrast_ratio(*color) >= Contrast::Body.ratio()),
        );
    }

    pub(crate) fn ansi(&mut self, palette: &[Option<Color>; 16]) {
        for (color, value) in TerminalColor::ANSI.iter().zip(palette) {
            if let Some(value) = value {
                self.terminal.set(*color, *value);
            }
        }
        let at = |color: TerminalColor| color.ansi_index().and_then(|index| palette[index]);
        for (role, color) in [
            (Role::Red, TerminalColor::Red),
            (Role::Green, TerminalColor::Green),
            (Role::Yellow, TerminalColor::Yellow),
            (Role::Blue, TerminalColor::Blue),
            (Role::Purple, TerminalColor::Magenta),
            (Role::Cyan, TerminalColor::Cyan),
        ] {
            if self.colors.get(role).is_none() {
                self.role(role, at(color));
            }
        }
    }

    pub(crate) fn statuses(&mut self) {
        for (status, hue) in [
            (Role::Error, Role::Red),
            (Role::Warning, Role::Yellow),
            (Role::Success, Role::Green),
        ] {
            if self.colors.get(status).is_none() {
                let declared = self.colors.get(hue);
                self.role(status, declared);
            }
        }
    }
}

pub(crate) fn color(key: &str, value: &str, ground: Option<Color>) -> Result<Color> {
    let parsed = parse(key, value)?;
    Ok(quantized(match ground {
        Some(ground) if parsed.a < 1.0 => ground.mix(parsed.with_alpha(1.0), parsed.a),
        _ => parsed,
    }))
}

pub(crate) fn overlay(key: &str, value: &str) -> Result<Color> {
    let [red, green, blue, alpha] = parse(key, value)?.to_rgba8();
    Ok(Color::rgba8(red, green, blue, alpha))
}

fn parse(key: &str, value: &str) -> Result<Color> {
    let trimmed = value.trim();
    let hex = match trimmed.starts_with('#') {
        true => trimmed.to_owned(),
        false => format!("#{trimmed}"),
    };
    Color::parse_hex(&hex).ok_or_else(|| Error::InvalidColor {
        key: key.to_owned(),
        value: value.to_owned(),
    })
}

pub(crate) fn quantized(color: Color) -> Color {
    let [red, green, blue, _] = color.to_rgba8();
    Color::rgb8(red, green, blue)
}
