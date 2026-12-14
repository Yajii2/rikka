use rikka_types::Color;

use crate::colors::{ResolvedColors, Role, ThemeColors};
use crate::hues;
use crate::overrides::ColorKey;
use crate::tone;
use crate::variant::Variant;

const _: () = assert!(<Role as ColorKey>::ALL.len() == Role::COUNT);

const NEUTRAL_CHROMA: f64 = 12.0;
const INK_CHROMA: f64 = 10.0;

struct Ink {
    tone: f32,
    ratio: f32,
}

struct Neutrals {
    surface: f32,
    overlay: f32,
    border: f32,
    text: Ink,
    subtext: Ink,
    muted: Ink,
}

const DARK: Neutrals = Neutrals {
    surface: 3.0,
    overlay: 7.0,
    border: 14.0,
    text: Ink {
        tone: 92.0,
        ratio: 7.0,
    },
    subtext: Ink {
        tone: 82.0,
        ratio: 4.5,
    },
    muted: Ink {
        tone: 70.0,
        ratio: 4.5,
    },
};

const LIGHT: Neutrals = Neutrals {
    surface: -2.0,
    overlay: -4.0,
    border: -12.0,
    text: Ink {
        tone: 14.0,
        ratio: 7.0,
    },
    subtext: Ink {
        tone: 30.0,
        ratio: 4.5,
    },
    muted: Ink {
        tone: 42.0,
        ratio: 4.5,
    },
};

pub(crate) fn resolve(colors: &ThemeColors, variant: Variant) -> ResolvedColors {
    let base = colors.base();
    let accent = colors.accent();
    let neutrals = match variant {
        Variant::Dark => &DARK,
        Variant::Light => &LIGHT,
    };
    let hues = hues::harmonized(accent, variant);
    let declared = |role: Role, derived: Color| colors.get(role).unwrap_or(derived);
    let red = declared(Role::Red, hues.red);
    let orange = declared(Role::Orange, hues.orange);
    let yellow = declared(Role::Yellow, hues.yellow);
    let green = declared(Role::Green, hues.green);
    let warning = match variant {
        Variant::Dark => yellow,
        Variant::Light => orange,
    };
    let ground = tone::measure(base);
    let neutral = |step: f32| tone::muted(base, ground + step, NEUTRAL_CHROMA);
    let ink = |ink: &Ink| legible(base, ink, variant);

    let mut resolved = [base; Role::COUNT];
    for role in Role::ALL {
        let derived = match role {
            Role::Base => base,
            Role::Surface => neutral(neutrals.surface),
            Role::Overlay => neutral(neutrals.overlay),
            Role::Border => neutral(neutrals.border),
            Role::Text => ink(&neutrals.text),
            Role::Subtext => ink(&neutrals.subtext),
            Role::Muted => ink(&neutrals.muted),
            Role::Cursor | Role::Accent => accent,
            Role::Error => red,
            Role::Warning => warning,
            Role::Success => green,
            Role::Red => red,
            Role::Orange => orange,
            Role::Yellow => yellow,
            Role::Green => green,
            Role::Cyan => hues.cyan,
            Role::Blue => hues.blue,
            Role::Purple => hues.purple,
            Role::Magenta => hues.magenta,
        };
        resolved[role.index()] = declared(*role, derived);
    }
    ResolvedColors::new(resolved)
}

fn legible(base: Color, ink: &Ink, variant: Variant) -> Color {
    tone::legible(base, ink.tone, variant, ink.ratio, |tone| {
        tone::muted(base, tone, INK_CHROMA)
    })
}
