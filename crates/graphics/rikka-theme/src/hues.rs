use rikka_material_color::harmonize;
use rikka_types::Color;

use crate::colors::Role;
use crate::tone::{self, from_rgb, rgb};
use crate::variant::Variant;

const TONE_DARK: f32 = 80.0;
const TONE_LIGHT: f32 = 40.0;

const RED: u32 = 0xf44336;
const ORANGE: u32 = 0xff9800;
const YELLOW: u32 = 0xffc107;
const GREEN: u32 = 0x4caf50;
const CYAN: u32 = 0x00bcd4;
const BLUE: u32 = 0x2196f3;
const PURPLE: u32 = 0x9c27b0;
const MAGENTA: u32 = 0xe91e63;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
    Magenta,
}

impl Hue {
    pub const ALL: [Hue; 8] = [
        Hue::Red,
        Hue::Orange,
        Hue::Yellow,
        Hue::Green,
        Hue::Cyan,
        Hue::Blue,
        Hue::Purple,
        Hue::Magenta,
    ];
}

impl From<Hue> for Role {
    fn from(hue: Hue) -> Role {
        match hue {
            Hue::Red => Role::Red,
            Hue::Orange => Role::Orange,
            Hue::Yellow => Role::Yellow,
            Hue::Green => Role::Green,
            Hue::Cyan => Role::Cyan,
            Hue::Blue => Role::Blue,
            Hue::Purple => Role::Purple,
            Hue::Magenta => Role::Magenta,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hues {
    pub(crate) red: Color,
    pub(crate) orange: Color,
    pub(crate) green: Color,
    pub(crate) yellow: Color,
    pub(crate) blue: Color,
    pub(crate) magenta: Color,
    pub(crate) purple: Color,
    pub(crate) cyan: Color,
}

impl Hues {
    pub(crate) fn from_fn(mut color: impl FnMut(Hue) -> Color) -> Hues {
        Hues {
            red: color(Hue::Red),
            orange: color(Hue::Orange),
            green: color(Hue::Green),
            yellow: color(Hue::Yellow),
            blue: color(Hue::Blue),
            magenta: color(Hue::Magenta),
            purple: color(Hue::Purple),
            cyan: color(Hue::Cyan),
        }
    }

    pub(crate) fn get(&self, hue: Hue) -> Color {
        match hue {
            Hue::Red => self.red,
            Hue::Orange => self.orange,
            Hue::Yellow => self.yellow,
            Hue::Green => self.green,
            Hue::Cyan => self.cyan,
            Hue::Blue => self.blue,
            Hue::Purple => self.purple,
            Hue::Magenta => self.magenta,
        }
    }
}

pub(crate) fn harmonized(source: Color, variant: Variant) -> Hues {
    let tone = match variant {
        Variant::Dark => TONE_DARK,
        Variant::Light => TONE_LIGHT,
    };
    let source = rgb(source);
    let hue =
        |design: u32| tone::with_tone(from_rgb(harmonize(rgb(Color::hex(design)), source)), tone);
    Hues::from_fn(|which| {
        hue(match which {
            Hue::Red => RED,
            Hue::Orange => ORANGE,
            Hue::Yellow => YELLOW,
            Hue::Green => GREEN,
            Hue::Cyan => CYAN,
            Hue::Blue => BLUE,
            Hue::Purple => PURPLE,
            Hue::Magenta => MAGENTA,
        })
    })
}
