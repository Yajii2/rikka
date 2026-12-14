use std::fs;
use std::process::ExitCode;

use rikka_theme::{
    ColorKey, EditorColor, Palette, Role, TerminalColor, Theme, ThemeSpec, Token, builtin_themes,
};
use rikka_types::Color;
use serde_json::{Map, Value, json};

fn main() -> ExitCode {
    let Some(output) = std::env::args().nth(1) else {
        eprintln!("usage: rikka-theme-palettes <output.json>");
        return ExitCode::FAILURE;
    };
    let mut specs: Vec<&ThemeSpec> = builtin_themes().iter().collect();
    specs.sort_by_key(|spec| (house_rank(&spec.slug), spec.slug.clone()));
    let themes: Vec<Value> = specs.into_iter().map(describe).collect();
    let mut text =
        serde_json::to_string_pretty(&json!({ "themes": themes })).expect("palettes serialize");
    text.push('\n');
    match fs::write(&output, text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("failed to write `{output}`: {error}");
            ExitCode::FAILURE
        }
    }
}

fn house_rank(slug: &str) -> u8 {
    match slug {
        Theme::DARK_SLUG => 0,
        Theme::LIGHT_SLUG => 1,
        _ => 2,
    }
}

fn describe(spec: &ThemeSpec) -> Value {
    let theme = Theme::from_spec(spec);
    let resolved = spec.colors.resolve(spec.variant);
    json!({
        "slug": spec.slug,
        "name": spec.name,
        "variant": spec.variant.slug(),
        "colors": table(Role::ALL, |role| resolved.get(role)),
        "toolkit": toolkit(theme.opaque_palette()),
        "terminal": table(TerminalColor::ALL, |color| theme.ansi().color(color)),
        "syntax": table(&Token::ALL, |token| theme.syntax().color(token)),
        "editor": table(&EditorColor::ALL, |color| theme.editor().color(color)),
    })
}

fn table<K: ColorKey>(keys: &[K], color: impl Fn(K) -> Color) -> Value {
    let entries: Map<String, Value> = keys
        .iter()
        .map(|key| (key.slug().to_owned(), Value::String(color(*key).to_hex())))
        .collect();
    Value::Object(entries)
}

fn toolkit(palette: Palette) -> Value {
    let roles = [
        ("background", palette.background),
        ("surface", palette.surface),
        ("surfaceVariant", palette.surface_variant),
        ("text", palette.text),
        ("textMuted", palette.text_muted),
        ("accent", palette.accent),
        ("onAccent", palette.on_accent),
        ("selection", palette.selection),
        ("onSelection", palette.on_selection),
        ("danger", palette.danger),
        ("warning", palette.warning),
        ("success", palette.success),
        ("outline", palette.outline),
    ];
    Value::Object(
        roles
            .into_iter()
            .map(|(name, color)| (name.to_owned(), Value::String(color.to_hex())))
            .collect(),
    )
}
