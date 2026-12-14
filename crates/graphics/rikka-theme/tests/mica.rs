use rikka_theme::winui::{self, AccentPalette};
use rikka_theme::{MicaKind, Theme, ThemeSpec, Translucency, Variant, builtin_themes};
use rikka_types::{Color, Mica};

fn session(blur: f32) -> Translucency {
    Translucency::opaque().with_blur(blur)
}

fn dark() -> ThemeSpec {
    builtin_themes()
        .iter()
        .find(|spec| spec.slug == Theme::DARK_SLUG)
        .cloned()
        .expect("the house dark theme is built in")
}

fn near(got: Color, want: u32) -> bool {
    let got = got.to_rgba8();
    let want = Color::hex(want).to_rgba8();
    (0..3).all(|at| got[at].abs_diff(want[at]) <= 1)
}

#[test]
fn winui_themes_wear_the_published_mica_recipes() {
    let cases = [
        (Variant::Dark, MicaKind::Base, 0x202020, 0.8),
        (Variant::Light, MicaKind::Base, 0xF3F3F3, 0.5),
        (Variant::Dark, MicaKind::Alt, 0x0A0A0A, 0.0),
        (Variant::Light, MicaKind::Alt, 0xDADADA, 0.5),
    ];
    for (variant, kind, tint, tint_opacity) in cases {
        let theme = winui::theme(variant, &AccentPalette::WINDOWS_DEFAULT).mica(kind);
        let mica = theme
            .translucency()
            .declared_mica()
            .expect("a mica theme declares its material");
        assert!(
            near(mica.tint(), tint),
            "{variant:?} {kind:?}: tint {:?}",
            mica.tint().to_hex()
        );
        assert_eq!(mica.tint_opacity(), tint_opacity, "{variant:?} {kind:?}");
        assert_eq!(mica.luminosity_opacity(), 1.0, "{variant:?} {kind:?}");
    }
}

#[test]
fn mica_specs_are_translucent_over_their_own_material() {
    for spec in builtin_themes() {
        for kind in [MicaKind::Base, MicaKind::Alt] {
            let dressed = spec.clone().mica(kind);
            let theme = Theme::from_spec(&dressed);
            let worn = Theme::from_spec(&dressed).with_translucency(session(32.0));
            let translucency = worn.translucency();
            assert_eq!(
                translucency.blur_radius(),
                Some(Mica::BLUR_RADIUS),
                "{} {kind:?}",
                spec.slug
            );
            assert_eq!(translucency.lens(), None, "mica never refracts");
            assert_eq!(translucency.mica(), theme.translucency().declared_mica());
            let palette = worn.palette();
            assert!(palette.background.a < palette.surface.a, "{}", spec.slug);
            for ink in [palette.text, palette.accent, palette.on_selection] {
                assert_eq!(ink.a, 1.0, "{}: inks stay opaque", spec.slug);
            }
            if kind == MicaKind::Base {
                assert_eq!(
                    theme.translucency().declared_mica().map(Mica::tint),
                    Some(theme.opaque_palette().background),
                    "{}: mica is tinted by the theme's own ground",
                    spec.slug
                );
            }
        }
    }
}

#[test]
fn mica_falls_back_to_the_solid_theme_without_blur() {
    let theme = Theme::from_spec(&dark().mica(MicaKind::Base));
    let unblurred = theme.clone().with_translucency(Translucency::opaque());
    assert!(!unblurred.translucency().is_translucent());
    assert_eq!(unblurred.palette(), unblurred.opaque_palette());
    assert_eq!(unblurred.translucency().mica(), None);

    let unreaching = theme.with_translucency(session(0.0));
    assert_eq!(
        unreaching.translucency().blur_radius(),
        Some(Mica::BLUR_RADIUS),
        "mica keeps its own reach whatever the glass radius"
    );
}

#[test]
fn glass_takes_the_place_of_mica() {
    let spec = dark().mica(MicaKind::Alt).liquid();
    assert_eq!(spec.mica, None);
    let theme = Theme::from_spec(&spec).with_translucency(session(32.0));
    assert_eq!(theme.translucency().mica(), None);
    assert!(theme.translucency().lens().is_some());
    assert_eq!(theme.translucency().blur_radius(), Some(32.0));
}

#[test]
fn mica_survives_the_theme_file() {
    let spec = dark().mica(MicaKind::Alt);
    let read = ThemeSpec::from_toml_str(&spec.to_toml()).expect("written theme reads back");
    assert_eq!(read, spec);
}
