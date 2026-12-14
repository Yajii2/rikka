use rikka_theme::{
    Accent, AccentPreset, ColorKey, Hue, Role, Theme, ThemeColors, ThemeSpec, Token, Variant,
    builtin_themes,
};
use rikka_types::Color;

const DARK_BASES: [u32; 4] = [0x000000, 0x1e1e2e, 0x282828, 0x3b2f2f];
const LIGHT_BASES: [u32; 4] = [0xffffff, 0xeff1f5, 0xfdf6e3, 0xd8d8d0];
const ACCENTS: [u32; 6] = [0x7aa2f7, 0xff5555, 0x50fa7b, 0xf1fa8c, 0x6f8396, 0x101010];
const BRIGHT_LUMINANCE: f32 = 0.55;

fn minimal(base: u32, accent: u32, variant: Variant) -> ThemeSpec {
    ThemeSpec::new(
        "Derived",
        "derived",
        variant,
        ThemeColors::new(Color::hex(base), Color::hex(accent)),
    )
    .expect("valid slug")
}

#[test]
fn derived_inks_stay_legible_on_their_base() {
    let cases = DARK_BASES
        .map(|base| (base, Variant::Dark))
        .into_iter()
        .chain(LIGHT_BASES.map(|base| (base, Variant::Light)));
    for (base, variant) in cases {
        for accent in ACCENTS {
            let spec = minimal(base, accent, variant);
            let colors = spec.colors.resolve(variant);
            for (role, ratio) in [(Role::Text, 7.0), (Role::Subtext, 4.5), (Role::Muted, 4.5)] {
                let measured = colors.get(Role::Base).contrast_ratio(colors.get(role));
                assert!(
                    measured >= ratio,
                    "{role:?} on {base:06x} ({variant:?}) is {measured:.2}"
                );
            }
            let theme = Theme::from_spec(&spec);
            let palette = theme.opaque_palette();
            let ansi = theme.ansi();
            for (fill, on) in [
                (palette.accent, palette.on_accent),
                (palette.danger, palette.on_danger),
                (palette.selection, palette.on_selection),
                (ansi.selection_background, ansi.selection_foreground),
            ] {
                assert!(fill.contrast_ratio(on) >= 4.5, "{base:06x}/{accent:06x}");
            }
        }
    }
}

#[test]
fn turned_themes_stay_legible_in_the_other_variant() {
    for spec in builtin_themes() {
        let other = match spec.variant {
            Variant::Dark => Variant::Light,
            Variant::Light => Variant::Dark,
        };
        let turned = spec.clone().turned(other);
        assert_eq!(turned.variant, other);
        assert_eq!(
            turned.colors.declared().count(),
            spec.colors.declared().count()
        );
        assert_eq!(turned.terminal.len(), spec.terminal.len());
        let base = turned.colors.base().relative_luminance();
        match other {
            Variant::Light => assert!(base > 0.4, "{} turns light", spec.slug),
            Variant::Dark => assert!(base < 0.1, "{} turns dark", spec.slug),
        }
        let colors = turned.colors.resolve(other);
        let base = colors.get(Role::Base);
        for role in [Role::Text, Role::Subtext, Role::Muted, Role::Accent] {
            let ratio = base.contrast_ratio(colors.get(role));
            assert!(
                ratio >= 4.5,
                "{} {role:?} after turning is {ratio:.2}",
                spec.slug
            );
        }
        let syntax = Theme::from_spec(&turned).syntax();
        for token in [Token::Keyword, Token::String, Token::Function] {
            let ratio = base.contrast_ratio(syntax.color(token));
            assert!(
                ratio >= 3.0,
                "{} {} after turning is {ratio:.2}",
                spec.slug,
                token.slug()
            );
        }
        assert_eq!(spec.clone().turned(spec.variant), *spec);
    }
}

#[test]
fn bright_hues_stay_bright_in_every_theme() {
    for spec in builtin_themes() {
        let theme = Theme::from_spec(spec);
        for hue in Hue::ALL {
            let luminance = theme.bright_hue(hue).relative_luminance();
            assert!(
                luminance >= BRIGHT_LUMINANCE,
                "{} {hue:?}: {luminance:.3}",
                spec.slug
            );
        }
    }
}

#[test]
fn declared_roles_are_kept_and_cleared_roles_derive_again() {
    let declared = Color::hex(0x123456);
    let mut colors =
        ThemeColors::new(Color::hex(0x1e1e2e), Color::hex(0x7aa2f7)).with(Role::Text, declared);
    assert_eq!(colors.resolve(Variant::Dark).get(Role::Text), declared);
    assert!(colors.derive(Role::Text));
    assert_ne!(colors.resolve(Variant::Dark).get(Role::Text), declared);
    assert!(!colors.derive(Role::Base));
    assert_eq!(colors.get(Role::Base), Some(Color::hex(0x1e1e2e)));
}

#[test]
fn accents_parse_from_their_setting_and_fit_the_theme() {
    for accent in [
        Accent::Theme,
        Accent::Preset(AccentPreset::Teal),
        Accent::Custom(Color::hex(0x8839ef)),
    ] {
        assert_eq!(Accent::parse(&accent.to_setting()), Some(accent));
    }
    assert_eq!(Accent::parse("chartreuse"), None);

    let mut spec = minimal(0x1e1e2e, 0x89b4fa, Variant::Dark);
    spec.colors.set(Role::Cursor, Color::hex(0x89b4fa));
    let worn = Theme::from_spec(&spec.clone().accented(Accent::Preset(AccentPreset::Red)));
    let fitted = AccentPreset::Red.fitted(Color::hex(0x89b4fa));
    assert_eq!(worn.opaque_palette().accent, fitted);
    let tone = |color: Color| color.relative_luminance();
    assert!((tone(fitted) - tone(Color::hex(0x89b4fa))).abs() < 0.03);
    assert_eq!(worn.ansi().cursor, fitted);

    let custom = Color::hex(0xe5c890);
    let worn = Theme::from_spec(&spec.clone().accented(Accent::Custom(custom)));
    assert_eq!(worn.opaque_palette().accent, custom);
    assert_eq!(spec.clone().accented(Accent::Theme), spec);
}
