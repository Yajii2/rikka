use std::path::PathBuf;

use rikka_theme::{Role, TerminalColor, ThemeColors, ThemeSpec, Token, Variant};
use rikka_types::Color;
use settings_themes::Draft;

fn spec() -> ThemeSpec {
    ThemeSpec::new(
        "Mine",
        "mine",
        Variant::Dark,
        ThemeColors::new(Color::hex(0x1e1e2e), Color::hex(0x89b4fa)),
    )
    .expect("valid slug")
}

#[test]
fn drafts_track_changes_against_what_was_saved() {
    let mut draft = Draft::new(spec());
    assert!(draft.is_new() && draft.is_modified());
    let mut saved = spec();
    "mine-2".clone_into(&mut saved.slug);
    draft.saved_as(saved, PathBuf::from("/themes/mine-2.toml"));
    assert!(!draft.is_new() && !draft.is_modified());
    assert_eq!(draft.spec().slug, "mine-2");

    draft.set(Role::Red, Color::hex(0xff0000));
    draft.set_terminal(TerminalColor::Black, Color::hex(0x000000));
    draft.set_syntax(Token::Comment, Color::hex(0x777777));
    assert!(draft.is_modified());
    assert_eq!(draft.overrides(), 3);

    draft.revert();
    assert!(!draft.is_modified());
    assert_eq!(draft.overrides(), 0);

    let reopened = Draft::open(spec(), PathBuf::from("/themes/mine.toml"));
    assert!(!reopened.is_modified());
}

#[test]
fn a_background_sets_the_variant_and_names_trim() {
    let mut draft = Draft::new(spec());
    draft.set_base(Color::hex(0xfafafa));
    assert_eq!(draft.spec().variant, Variant::Light);
    draft.set(Role::Base, Color::hex(0x101010));
    assert_eq!(draft.spec().variant, Variant::Dark);

    draft.rename("   ");
    assert!(!draft.is_named());
    draft.rename("  Night  ");
    assert_eq!(draft.spec().name, "Night");
}

#[test]
fn deriving_everything_keeps_only_base_and_accent() {
    let mut draft = Draft::new(spec());
    draft.set(Role::Text, Color::hex(0xffffff));
    draft.set_syntax(Token::Keyword, Color::hex(0xff79c6));
    draft.derive_all();
    assert_eq!(draft.overrides(), 0);
    assert_eq!(draft.spec().colors.base(), Color::hex(0x1e1e2e));

    draft.turn(Variant::Light);
    assert_eq!(draft.spec().variant, Variant::Light);
    assert!(draft.spec().colors.base().relative_luminance() > 0.4);
}
