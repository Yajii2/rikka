use rikka_theme::{Role, TerminalColor, Variant};
use rikka_types::Color;

use crate::{imported, wearable};

fn entry(key: &str, [red, green, blue]: [u8; 3]) -> String {
    let channel = |value: u8| f32::from(value) / 255.0;
    format!(
        "<key>{key}</key><dict><key>Color Space</key><string>sRGB</string>\
         <key>Blue Component</key><real>{}</real><key>Green Component</key><real>{}</real>\
         <key>Red Component</key><real>{}</real></dict>",
        channel(blue),
        channel(green),
        channel(red)
    )
}

#[test]
fn iterm_presets_give_terminal_and_hues() {
    let mut dict = String::new();
    dict.push_str(&entry("Background Color", [0xfd, 0xf6, 0xe3]));
    dict.push_str(&entry("Foreground Color", [0x58, 0x6e, 0x75]));
    dict.push_str(&entry("Cursor Color", [0x58, 0x6e, 0x75]));
    dict.push_str(&entry("Selection Color", [0xee, 0xe8, 0xd5]));
    dict.push_str(&entry("Selected Text Color", [0x07, 0x36, 0x42]));
    let ansi = [
        [0x07, 0x36, 0x42],
        [0xdc, 0x32, 0x2f],
        [0x85, 0x99, 0x00],
        [0xb5, 0x89, 0x00],
        [0x26, 0x8b, 0xd2],
        [0xd3, 0x36, 0x82],
        [0x2a, 0xa1, 0x98],
        [0xee, 0xe8, 0xd5],
    ];
    for (index, rgb) in ansi.iter().chain(ansi.iter()).enumerate() {
        dict.push_str(&entry(&format!("Ansi {index} Color"), *rgb));
    }
    let source = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>{dict}</dict></plist>"
    );

    let theme = imported("Solarized Light.itermcolors", &source);
    assert_eq!(theme.name, "Solarized Light");
    assert_eq!(theme.variant, Variant::Light);
    assert_eq!(theme.colors.base().to_hex(), "#fdf6e3");
    assert_eq!(theme.colors.accent().to_hex(), "#268bd2");
    assert_eq!(
        theme.colors.get(Role::Green).map(Color::to_hex).as_deref(),
        Some("#859900")
    );
    assert_eq!(
        theme
            .terminal
            .get(TerminalColor::BrightCyan)
            .map(Color::to_hex)
            .as_deref(),
        Some("#2aa198")
    );
    for (color, hex) in [
        (TerminalColor::SelectionBackground, "#eee8d5"),
        (TerminalColor::SelectionForeground, "#073642"),
    ] {
        assert_eq!(
            theme.terminal.get(color).map(Color::to_hex).as_deref(),
            Some(hex)
        );
    }
    wearable(theme);
}
