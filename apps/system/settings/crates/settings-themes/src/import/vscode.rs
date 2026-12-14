use rikka_theme::{ColorKey, EditorColor, Role, TerminalColor, Token, Variant};
use rikka_types::Color;
use serde_json::{Map, Value};

use crate::import::error::{Error, Result};
use crate::import::imported::{self, Imported};
use crate::import::jsonc;

const BACKGROUND: &str = "editor.background";

const ACCENT: [&str; 4] = [
    "activityBarBadge.background",
    "button.background",
    "focusBorder",
    "textLink.foreground",
];

const ROLES: [(Role, &[&str]); 7] = [
    (
        Role::Surface,
        &[
            "editorWidget.background",
            "dropdown.background",
            "sideBar.background",
        ],
    ),
    (Role::Overlay, &["input.background", "list.hoverBackground"]),
    (
        Role::Border,
        &["panel.border", "editorGroup.border", "widget.border"],
    ),
    (Role::Cursor, &["editorCursor.foreground"]),
    (Role::Error, &["errorForeground", "editorError.foreground"]),
    (Role::Warning, &["editorWarning.foreground"]),
    (Role::Success, &["gitDecoration.addedResourceForeground"]),
];

const TERMINAL: [(TerminalColor, &str); 22] = [
    (TerminalColor::Foreground, "terminal.foreground"),
    (TerminalColor::Background, "terminal.background"),
    (TerminalColor::Cursor, "terminalCursor.foreground"),
    (TerminalColor::CursorText, "terminalCursor.background"),
    (
        TerminalColor::SelectionBackground,
        "terminal.selectionBackground",
    ),
    (
        TerminalColor::SelectionForeground,
        "terminal.selectionForeground",
    ),
    (TerminalColor::Black, "terminal.ansiBlack"),
    (TerminalColor::Red, "terminal.ansiRed"),
    (TerminalColor::Green, "terminal.ansiGreen"),
    (TerminalColor::Yellow, "terminal.ansiYellow"),
    (TerminalColor::Blue, "terminal.ansiBlue"),
    (TerminalColor::Magenta, "terminal.ansiMagenta"),
    (TerminalColor::Cyan, "terminal.ansiCyan"),
    (TerminalColor::White, "terminal.ansiWhite"),
    (TerminalColor::BrightBlack, "terminal.ansiBrightBlack"),
    (TerminalColor::BrightRed, "terminal.ansiBrightRed"),
    (TerminalColor::BrightGreen, "terminal.ansiBrightGreen"),
    (TerminalColor::BrightYellow, "terminal.ansiBrightYellow"),
    (TerminalColor::BrightBlue, "terminal.ansiBrightBlue"),
    (TerminalColor::BrightMagenta, "terminal.ansiBrightMagenta"),
    (TerminalColor::BrightCyan, "terminal.ansiBrightCyan"),
    (TerminalColor::BrightWhite, "terminal.ansiBrightWhite"),
];

const EDITOR: [(EditorColor, &[&str]); 9] = [
    (EditorColor::Selection, &["editor.selectionBackground"]),
    (EditorColor::FindMatch, &["editor.findMatchBackground"]),
    (
        EditorColor::FindHighlight,
        &["editor.findMatchHighlightBackground"],
    ),
    (
        EditorColor::DebugLine,
        &["editor.stackFrameHighlightBackground"],
    ),
    (
        EditorColor::Inserted,
        &[
            "diffEditor.insertedLineBackground",
            "diffEditor.insertedTextBackground",
        ],
    ),
    (
        EditorColor::Removed,
        &[
            "diffEditor.removedLineBackground",
            "diffEditor.removedTextBackground",
        ],
    ),
    (EditorColor::GutterAdded, &["editorGutter.addedBackground"]),
    (
        EditorColor::GutterModified,
        &["editorGutter.modifiedBackground"],
    ),
    (
        EditorColor::GutterDeleted,
        &["editorGutter.deletedBackground"],
    ),
];

const SCOPES: [(Token, &[&str]); 17] = [
    (Token::Comment, &["comment.line", "comment"]),
    (
        Token::Keyword,
        &["keyword.control", "keyword", "storage.type"],
    ),
    (Token::Operator, &["keyword.operator"]),
    (
        Token::Punctuation,
        &["punctuation.separator", "punctuation"],
    ),
    (Token::String, &["string.quoted", "string"]),
    (Token::Escape, &["constant.character.escape"]),
    (Token::Number, &["constant.numeric"]),
    (
        Token::Constant,
        &["constant.language", "variable.other.constant", "constant"],
    ),
    (
        Token::Function,
        &["entity.name.function", "support.function"],
    ),
    (
        Token::Type,
        &["entity.name.type", "support.type", "entity.name.class"],
    ),
    (
        Token::Variable,
        &["variable.other.readwrite", "variable.other", "variable"],
    ),
    (
        Token::Property,
        &[
            "variable.other.property",
            "variable.other.object.property",
            "support.type.property-name",
        ],
    ),
    (Token::Parameter, &["variable.parameter"]),
    (Token::Attribute, &["entity.other.attribute-name"]),
    (Token::Tag, &["entity.name.tag"]),
    (
        Token::Namespace,
        &["entity.name.namespace", "entity.name.type.module"],
    ),
    (Token::Error, &["invalid.illegal", "invalid"]),
];

struct Rule<'a> {
    selectors: Vec<&'a str>,
    foreground: &'a str,
}

pub(crate) fn import(source: &str, stem: &str) -> Result<Imported> {
    let document: Value = serde_json::from_str(&jsonc::strip(source))?;
    let empty = Map::new();
    let colors = document
        .get("colors")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let raw = |key: &str| colors.get(key).and_then(Value::as_str);
    let base = imported::color(
        BACKGROUND,
        raw(BACKGROUND).ok_or_else(|| Error::Missing(BACKGROUND.to_owned()))?,
        None,
    )?;
    let named = |key: &str| -> Result<Option<Color>> {
        raw(key)
            .map(|value| imported::color(key, value, Some(base)))
            .transpose()
    };
    let first = |keys: &[&str]| -> Result<Option<Color>> {
        for key in keys {
            if let Some(color) = named(key)? {
                return Ok(Some(color));
            }
        }
        Ok(None)
    };
    let opaque_first = |keys: &[&str]| -> Result<Option<Color>> {
        for key in keys {
            let opaque = raw(key)
                .and_then(|value| Color::parse_hex(value.trim()))
                .is_some_and(|color| color.a >= 1.0);
            if opaque && let Some(color) = named(key)? {
                return Ok(Some(color));
            }
        }
        first(keys)
    };

    let foreground = first(&["editor.foreground", "foreground"])?;
    let accent = opaque_first(&ACCENT)?
        .or(foreground)
        .ok_or_else(|| Error::Missing(ACCENT[0].to_owned()))?;
    let name = document
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or(stem);
    let mut theme = Imported::new(name, base, accent);
    theme.author = document
        .get("author")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if let Some(kind) = document.get("type").and_then(Value::as_str) {
        theme.variant = match kind {
            "light" | "hcLight" => Variant::Light,
            _ => Variant::Dark,
        };
    }
    theme.ink(Role::Text, foreground);
    theme.ink(Role::Subtext, named("descriptionForeground")?);
    for (role, keys) in ROLES {
        theme.role(role, first(keys)?);
    }

    let mut ansi = [None; 16];
    for (color, key) in TERMINAL {
        let Some(value) = named(key)? else { continue };
        match color.ansi_index() {
            Some(index) => ansi[index] = Some(value),
            None => theme.terminal.set(color, value),
        }
    }
    theme.ansi(&ansi);
    theme.statuses();

    for (color, keys) in EDITOR {
        let Some((key, value)) = keys.iter().find_map(|key| Some((*key, raw(key)?))) else {
            continue;
        };
        theme.editor.set(color, imported::overlay(key, value)?);
    }

    let rules = rules(&document);
    let unstyled =
        foreground.unwrap_or_else(|| theme.colors.resolve(theme.variant).get(Role::Text));
    for (token, probes) in SCOPES {
        let found = probes.iter().find_map(|probe| best(&rules, probe));
        let color = match found {
            Some(value) => imported::color(token.slug(), value, Some(base))?,
            None => unstyled,
        };
        theme.syntax.set(token, color);
    }
    Ok(theme)
}

fn rules(document: &Value) -> Vec<Rule<'_>> {
    let Some(entries) = document.get("tokenColors").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let foreground = entry.get("settings")?.get("foreground")?.as_str()?;
            let selectors = match entry.get("scope")? {
                Value::String(scope) => scope.split(',').map(str::trim).collect(),
                Value::Array(scopes) => scopes
                    .iter()
                    .filter_map(Value::as_str)
                    .flat_map(|scope| scope.split(','))
                    .map(str::trim)
                    .collect(),
                _ => return None,
            };
            Some(Rule {
                selectors,
                foreground,
            })
        })
        .collect()
}

fn best<'a>(rules: &[Rule<'a>], probe: &str) -> Option<&'a str> {
    let mut found = None;
    let mut depth = 0;
    for rule in rules {
        for selector in &rule.selectors {
            let plain = !selector.is_empty()
                && !selector.starts_with('-')
                && !selector.contains(|character: char| {
                    character.is_whitespace() || "()|&".contains(character)
                });
            let matches = probe == *selector
                || probe
                    .strip_prefix(selector)
                    .is_some_and(|rest| rest.starts_with('.'));
            let segments = selector.split('.').count();
            if plain && matches && segments >= depth {
                depth = segments;
                found = Some(rule.foreground);
            }
        }
    }
    found
}
