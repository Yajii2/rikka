use rikka_theme::{Role, TerminalColor, Token, Variant};
use rikka_types::Color;

use crate::{imported, wearable};

const PALETTE: [(&str, &str); 16] = [
    ("base00", "1d1f21"),
    ("base01", "282a2e"),
    ("base02", "373b41"),
    ("base03", "969896"),
    ("base04", "b4b7b4"),
    ("base05", "c5c8c6"),
    ("base06", "e0e0e0"),
    ("base07", "ffffff"),
    ("base08", "cc6666"),
    ("base09", "de935f"),
    ("base0A", "f0c674"),
    ("base0B", "b5bd68"),
    ("base0C", "8abeb7"),
    ("base0D", "81a2be"),
    ("base0E", "b294bb"),
    ("base0F", "a3685a"),
];

const BASE24: [(&str, &str); 8] = [
    ("base10", "16181a"),
    ("base11", "0f1011"),
    ("base12", "ff7777"),
    ("base13", "ffd787"),
    ("base14", "c6ce79"),
    ("base15", "9bd0c8"),
    ("base16", "92b3cf"),
    ("base17", "c3a5cc"),
];

fn hex(value: &str) -> Color {
    Color::parse_hex(&format!("#{value}")).expect("hex")
}

fn tinted(system: &str, extra: &[(&str, &str)]) -> String {
    let mut source = format!(
        "system: \"{system}\"\nname: \"Tomorrow Night\" # the name\nauthor: 'Chris Kempson'\nvariant: \"dark\"\npalette:\n"
    );
    for (key, value) in PALETTE.iter().chain(extra) {
        source.push_str(&format!("  {key}: \"#{value}\"\n"));
    }
    source
}

#[test]
fn tinted_base16_maps_onto_roles_terminal_and_syntax() {
    let theme = imported("tomorrow-night.yaml", &tinted("base16", &[]));
    assert_eq!(theme.name, "Tomorrow Night");
    assert_eq!(theme.author.as_deref(), Some("Chris Kempson"));
    assert_eq!(theme.variant, Variant::Dark);
    assert_eq!(theme.colors.base(), hex("1d1f21"));
    assert_eq!(theme.colors.accent(), hex("81a2be"));
    assert_eq!(theme.colors.get(Role::Text), Some(hex("c5c8c6")));
    assert_eq!(theme.colors.get(Role::Orange), Some(hex("de935f")));
    assert_eq!(
        theme.terminal.get(TerminalColor::BrightRed),
        Some(hex("cc6666"))
    );
    assert_eq!(
        theme.terminal.get(TerminalColor::BrightWhite),
        Some(hex("ffffff"))
    );
    assert_eq!(theme.syntax.get(Token::Keyword), Some(hex("b294bb")));
    assert_eq!(theme.syntax.get(Token::Comment), Some(hex("969896")));
    wearable(theme);
}

#[test]
fn base24_brightens_the_terminal() {
    let theme = imported("scheme.yml", &tinted("base24", &BASE24));
    assert_eq!(
        theme.terminal.get(TerminalColor::BrightRed),
        Some(hex("ff7777"))
    );
    assert_eq!(
        theme.terminal.get(TerminalColor::BrightMagenta),
        Some(hex("c3a5cc"))
    );
}

#[test]
fn legacy_schemes_without_hashes_read_too() {
    let mut source = "scheme: \"Legacy Light\"\nauthor: \"Someone\"\n".to_owned();
    for (key, value) in PALETTE {
        let light = match key {
            "base00" => "fafafa",
            "base05" => "383a42",
            _ => value,
        };
        source.push_str(&format!("{key}: \"{light}\"\n"));
    }
    let theme = imported("legacy.yaml", &source);
    assert_eq!(theme.name, "Legacy Light");
    assert_eq!(theme.variant, Variant::Light);
    assert_eq!(theme.colors.base(), hex("fafafa"));
    assert_eq!(theme.colors.get(Role::Text), Some(hex("383a42")));
}
