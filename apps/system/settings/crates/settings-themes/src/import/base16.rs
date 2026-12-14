use std::collections::HashMap;

use rikka_theme::{Role, TerminalColor, Token, Variant};
use rikka_types::Color;

use crate::import::error::{Error, Result};
use crate::import::imported::{self, Imported};

const BASE24_KEY: &str = "base10";

const TERMINAL: [(TerminalColor, &str, &str); 19] = [
    (TerminalColor::Foreground, "base05", "base05"),
    (TerminalColor::Background, "base00", "base00"),
    (TerminalColor::Cursor, "base05", "base05"),
    (TerminalColor::Black, "base00", "base00"),
    (TerminalColor::Red, "base08", "base08"),
    (TerminalColor::Green, "base0B", "base0B"),
    (TerminalColor::Yellow, "base0A", "base0A"),
    (TerminalColor::Blue, "base0D", "base0D"),
    (TerminalColor::Magenta, "base0E", "base0E"),
    (TerminalColor::Cyan, "base0C", "base0C"),
    (TerminalColor::White, "base05", "base05"),
    (TerminalColor::BrightBlack, "base03", "base03"),
    (TerminalColor::BrightRed, "base08", "base12"),
    (TerminalColor::BrightGreen, "base0B", "base14"),
    (TerminalColor::BrightYellow, "base0A", "base13"),
    (TerminalColor::BrightBlue, "base0D", "base16"),
    (TerminalColor::BrightMagenta, "base0E", "base17"),
    (TerminalColor::BrightCyan, "base0C", "base15"),
    (TerminalColor::BrightWhite, "base07", "base07"),
];

const ROLES: [(Role, &str); 13] = [
    (Role::Surface, "base01"),
    (Role::Overlay, "base02"),
    (Role::Border, "base02"),
    (Role::Cursor, "base05"),
    (Role::Red, "base08"),
    (Role::Orange, "base09"),
    (Role::Yellow, "base0A"),
    (Role::Green, "base0B"),
    (Role::Cyan, "base0C"),
    (Role::Blue, "base0D"),
    (Role::Purple, "base0E"),
    (Role::Error, "base08"),
    (Role::Success, "base0B"),
];

const SYNTAX: [(Token, &str); 17] = [
    (Token::Comment, "base03"),
    (Token::Keyword, "base0E"),
    (Token::Operator, "base05"),
    (Token::Punctuation, "base05"),
    (Token::String, "base0B"),
    (Token::Escape, "base0C"),
    (Token::Number, "base09"),
    (Token::Constant, "base09"),
    (Token::Function, "base0D"),
    (Token::Type, "base0A"),
    (Token::Variable, "base08"),
    (Token::Property, "base08"),
    (Token::Parameter, "base08"),
    (Token::Attribute, "base09"),
    (Token::Tag, "base08"),
    (Token::Namespace, "base0A"),
    (Token::Error, "base08"),
];

pub(crate) fn import(source: &str, stem: &str) -> Result<Imported> {
    let entries = read(source)?;
    let text = |key: &str| entries.get(&key.to_ascii_lowercase()).map(String::as_str);
    let color = |key: &str| -> Result<Color> {
        let value = text(key).ok_or_else(|| Error::Missing(key.to_owned()))?;
        imported::color(key, value, None)
    };
    let base24 = text(BASE24_KEY).is_some();
    let name = text("name")
        .or_else(|| text("scheme"))
        .filter(|name| !name.is_empty())
        .unwrap_or(stem);

    let mut theme = Imported::new(name, color("base00")?, color("base0D")?);
    theme.author = text("author")
        .filter(|author| !author.is_empty())
        .map(str::to_owned);
    if let Some(variant) = text("variant") {
        theme.variant = match variant {
            "light" => Variant::Light,
            _ => Variant::Dark,
        };
    }
    for (role, key) in ROLES {
        theme.role(role, Some(color(key)?));
    }
    theme.role(Role::Warning, Some(color("base0A")?));
    theme.ink(Role::Text, Some(color("base05")?));
    theme.ink(Role::Subtext, Some(color("base04")?));
    for (terminal, base16, base24_key) in TERMINAL {
        let key = match base24 {
            true => base24_key,
            false => base16,
        };
        theme.terminal.set(terminal, color(key)?);
    }
    for (token, key) in SYNTAX {
        theme.syntax.set(token, color(key)?);
    }
    Ok(theme)
}

fn read(source: &str) -> Result<HashMap<String, String>> {
    let mut entries = HashMap::new();
    for (index, line) in source.lines().enumerate() {
        let number = index + 1;
        let content = line.trim();
        if content.is_empty() || content.starts_with('#') || content == "---" {
            continue;
        }
        let Some((key, value)) = content.split_once(':') else {
            return Err(Error::Yaml {
                line: number,
                reason: "expected `key: value`",
            });
        };
        let value = scalar(value.trim()).ok_or(Error::Yaml {
            line: number,
            reason: "unterminated quoted value",
        })?;
        entries.insert(key.trim().to_ascii_lowercase(), value);
    }
    Ok(entries)
}

fn scalar(value: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if let Some(rest) = value.strip_prefix(quote) {
            let end = rest.find(quote)?;
            return Some(rest[..end].to_owned());
        }
    }
    let unquoted = match value.find(" #") {
        Some(comment) => &value[..comment],
        None => value,
    };
    Some(unquoted.trim().to_owned())
}
