use std::collections::HashMap;

use rikka_theme::{Role, TerminalColor};
use rikka_types::Color;
use rikka_xml::Element;

use crate::import::error::{Error, Result};
use crate::import::imported::{Imported, quantized};

const BACKGROUND: &str = "Background Color";
const FOREGROUND: &str = "Foreground Color";
const CURSOR: &str = "Cursor Color";
const CURSOR_TEXT: &str = "Cursor Text Color";
const SELECTION: &str = "Selection Color";
const SELECTED_TEXT: &str = "Selected Text Color";
const ANSI_COUNT: usize = 16;

pub(crate) fn import(source: &str, stem: &str) -> Result<Imported> {
    let document = rikka_xml::parse(source)?;
    let root = std::iter::once(&document)
        .chain(document.descendants())
        .find(|element| element.name() == "dict")
        .ok_or_else(|| Error::Missing(BACKGROUND.to_owned()))?;
    let colors = entries(root)
        .filter_map(|(key, value)| Some((key, color(value)?)))
        .collect::<HashMap<String, Color>>();
    let get = |key: &str| colors.get(key).copied();
    let base = get(BACKGROUND).ok_or_else(|| Error::Missing(BACKGROUND.to_owned()))?;
    let mut ansi = [None; ANSI_COUNT];
    for (index, slot) in ansi.iter_mut().enumerate() {
        *slot = get(&format!("Ansi {index} Color"));
    }
    let blue = TerminalColor::Blue
        .ansi_index()
        .and_then(|index| ansi[index]);
    let foreground = get(FOREGROUND);
    let accent = blue
        .or(foreground)
        .ok_or_else(|| Error::Missing(FOREGROUND.to_owned()))?;

    let mut theme = Imported::new(stem, base, accent);
    theme.ink(Role::Text, foreground);
    theme.role(Role::Cursor, get(CURSOR));
    for (terminal, key) in [
        (TerminalColor::Foreground, FOREGROUND),
        (TerminalColor::Background, BACKGROUND),
        (TerminalColor::Cursor, CURSOR),
        (TerminalColor::CursorText, CURSOR_TEXT),
        (TerminalColor::SelectionBackground, SELECTION),
        (TerminalColor::SelectionForeground, SELECTED_TEXT),
    ] {
        if let Some(color) = get(key) {
            theme.terminal.set(terminal, color);
        }
    }
    theme.ansi(&ansi);
    theme.statuses();
    Ok(theme)
}

fn entries<'e, 'a>(dict: &'e Element<'a>) -> impl Iterator<Item = (String, &'e Element<'a>)> {
    let children: Vec<&'e Element<'a>> = dict.children().collect();
    let (pairs, _) = children.as_chunks::<2>();
    pairs
        .iter()
        .filter(|[key, _]| key.name() == "key")
        .map(|[key, value]| (key.text().into_owned(), *value))
        .collect::<Vec<_>>()
        .into_iter()
}

fn color(dict: &Element<'_>) -> Option<Color> {
    if dict.name() != "dict" {
        return None;
    }
    let components: HashMap<String, f32> = entries(dict)
        .filter_map(|(key, value)| Some((key, value.text().trim().parse().ok()?)))
        .collect();
    let channel = |name: &str| components.get(name).copied();
    Some(quantized(Color::rgb(
        channel("Red Component")?,
        channel("Green Component")?,
        channel("Blue Component")?,
    )))
}
