use rikka_theme::{EditorColor, Role, TerminalColor, Token, Variant};
use rikka_types::Color;

use crate::{imported, wearable};

const THEME: &str = r##"{
  // A comment, then a trailing comma below.
  "name": "Sample Night",
  "type": "dark",
  "colors": {
    "editor.background": "#1e1e2e",
    "editor.foreground": "#cdd6f4",
    "focusBorder": "#cba6f780",
    "activityBarBadge.background": "#cba6f7",
    "descriptionForeground": "#313244", /* too faint to read */
    "terminal.ansiRed": "#f38ba8",
    "terminal.ansiBrightRed": "#f37799",
    "terminal.background": "#11111b",
    "terminal.selectionBackground": "#585b70",
    "diffEditor.insertedTextBackground": "#a6e3a133",
    "diffEditor.insertedLineBackground": "#a6e3a126",
    "editorGutter.deletedBackground": "#f38ba8",
  },
  "tokenColors": [
    { "scope": "keyword", "settings": { "foreground": "#cba6f7" } },
    { "scope": ["keyword.control", "storage.type"], "settings": { "foreground": "#f5c2e7" } },
    { "scope": "keyword.control", "settings": { "foreground": "#fab387" } },
    { "scope": "source.rust string", "settings": { "foreground": "#000000" } },
    { "scope": "string, string.quoted", "settings": { "foreground": "#a6e3a180" } },
    { "settings": { "foreground": "#ffffff" } },
  ],
}"##;

#[test]
fn vscode_themes_resolve_roles_terminal_and_scopes() {
    let theme = imported("Sample.json", THEME);
    assert_eq!(theme.name, "Sample Night");
    assert_eq!(theme.variant, Variant::Dark);
    assert_eq!(theme.colors.accent(), Color::hex(0xcba6f7));
    assert_eq!(theme.colors.get(Role::Text), Some(Color::hex(0xcdd6f4)));
    assert_eq!(theme.colors.get(Role::Subtext), None);
    assert_eq!(theme.colors.get(Role::Red), Some(Color::hex(0xf38ba8)));
    assert_eq!(theme.colors.get(Role::Error), Some(Color::hex(0xf38ba8)));
    assert_eq!(
        theme.terminal.get(TerminalColor::BrightRed),
        Some(Color::hex(0xf37799))
    );
    assert_eq!(
        theme.terminal.get(TerminalColor::Background),
        Some(Color::hex(0x11111b))
    );

    assert_eq!(
        theme.terminal.get(TerminalColor::SelectionBackground),
        Some(Color::hex(0x585b70))
    );
    assert_eq!(
        theme.editor.get(EditorColor::Inserted),
        Some(Color::rgba8(0xa6, 0xe3, 0xa1, 0x26))
    );
    assert_eq!(
        theme.editor.get(EditorColor::GutterDeleted),
        Some(Color::hex(0xf38ba8))
    );
    assert_eq!(theme.editor.get(EditorColor::Removed), None);

    assert_eq!(theme.syntax.get(Token::Keyword), Some(Color::hex(0xfab387)));
    let string = theme.syntax.get(Token::String).expect("string colour");
    let blended = Color::hex(0x1e1e2e).mix(Color::hex(0xa6e3a1), 128.0 / 255.0);
    assert_eq!(string.to_hex(), blended.to_hex());
    assert_eq!(theme.syntax.get(Token::Tag), Some(Color::hex(0xcdd6f4)));
    wearable(theme);
}

#[test]
fn light_types_and_missing_names_fall_back() {
    let source = r##"{ "type": "light", "colors": { "editor.background": "#ffffff", "button.background": "#0969da" } }"##;
    let theme = imported("github-light.jsonc", source);
    assert_eq!(theme.name, "github-light");
    assert_eq!(theme.variant, Variant::Light);
    assert_eq!(theme.colors.accent(), Color::hex(0x0969da));
}
