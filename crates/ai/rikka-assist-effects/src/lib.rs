use std::path::Path;
use std::sync::LazyLock;

use rikka_effects::{ColorLookup, Effect, Kind, Knob, Unit};
use rikka_prompt::{listed, number};
use serde_json::{Map, Value as Json};

const MAX_LOOKUP_BYTES: u64 = 64 << 20;
pub const TABLE: &str = "table";

struct Named {
    name: String,
    kind: Kind,
    defaults: Map<String, Json>,
}

static EFFECTS: LazyLock<Vec<Named>> = LazyLock::new(|| {
    Kind::ALL
        .iter()
        .filter_map(|kind| {
            let Ok(Json::Object(mut defaults)) = serde_json::to_value(kind.default_effect()) else {
                return None;
            };
            let Some(Json::String(name)) = defaults.remove("kind") else {
                return None;
            };
            Some(Named {
                name,
                kind: *kind,
                defaults,
            })
        })
        .collect()
});

pub fn names() -> impl Iterator<Item = &'static str> {
    EFFECTS.iter().map(|named| named.name.as_str())
}

#[must_use]
pub fn find(name: &str) -> Option<Kind> {
    EFFECTS
        .iter()
        .find(|named| named.name == name)
        .map(|named| named.kind)
}

#[must_use]
pub fn name_of(kind: Kind) -> &'static str {
    EFFECTS
        .iter()
        .find(|named| named.kind == kind)
        .map_or("", |named| named.name.as_str())
}

#[must_use]
pub fn settings_of(effect: &Effect) -> Map<String, Json> {
    match serde_json::to_value(effect) {
        Ok(Json::Object(mut fields)) => {
            fields.remove("kind");
            fields
        }
        _ => Map::new(),
    }
}

pub fn effect(kind: Kind, mut params: Map<String, Json>) -> Result<Effect, String> {
    let named = EFFECTS
        .iter()
        .find(|named| named.kind == kind)
        .ok_or_else(|| "this effect cannot be described".to_owned())?;
    if kind == Kind::ColorLookup {
        let path = params.remove(TABLE).ok_or_else(|| {
            format!(
                "`{}` needs `{TABLE}`: the absolute path of a .cube or .3dl file",
                named.name
            )
        })?;
        if let Some(name) = params.keys().next() {
            return Err(format!(
                "`{}` takes only `{TABLE}`, not `{name}`",
                named.name
            ));
        }
        return lookup(&path).map(Effect::from);
    }
    known_fields(&named.defaults, &params, "")?;
    params.insert("kind".to_owned(), Json::String(named.name.clone()));
    let effect: Effect = serde_json::from_value(Json::Object(params))
        .map_err(|error| format!("`{}`: {error}", named.name))?;
    for knob in effect.knobs() {
        let Some(value) = effect.value(knob.key) else {
            continue;
        };
        if !(knob.scale.range.contains(&value)) {
            return Err(format!(
                "`{}` is {}, outside {}",
                knob.key,
                number(f64::from(value)),
                range(knob)
            ));
        }
    }
    Ok(effect.checked())
}

pub fn named(name: &str, params: Map<String, Json>) -> Result<Effect, String> {
    let kind = find(name).ok_or_else(|| unknown(name, &names().collect::<Vec<_>>()))?;
    effect(kind, params)
}

pub fn retuned(effect: &Effect, params: Map<String, Json>) -> Result<Effect, String> {
    let mut merged = settings_of(effect);
    merge(&mut merged, params);
    self::effect(effect.kind(), merged)
}

#[must_use]
pub fn unknown(name: &str, among: &[&str]) -> String {
    let near: Vec<&str> = among
        .iter()
        .copied()
        .filter(|known| {
            known.contains(name)
                || name.contains(known)
                || name
                    .split('_')
                    .any(|part| part.len() > 3 && known.contains(part))
        })
        .collect();
    match near.is_empty() {
        true => format!(
            "there is no \"{name}\"; the choices are {}",
            among.join(", ")
        ),
        false => format!("there is no \"{name}\"; perhaps {}", near.join(", ")),
    }
}

#[must_use]
pub fn table() -> String {
    EFFECTS
        .iter()
        .map(|named| {
            let fields = match named.kind {
                Kind::ColorLookup => {
                    vec![format!(
                        "`{TABLE}` absolute path of a .cube or .3dl file, required"
                    )]
                }
                kind => described(kind.default_effect().knobs(), &named.defaults, ""),
            };
            format!("- `{}`: {}", named.name, fields.join("; "))
        })
        .collect::<Vec<String>>()
        .join("\n")
}

fn merge(into: &mut Map<String, Json>, from: Map<String, Json>) {
    for (name, value) in from {
        match (into.get_mut(&name), value) {
            (Some(Json::Object(inner)), Json::Object(given)) => merge(inner, given),
            (_, value) => {
                into.insert(name, value);
            }
        }
    }
}

fn known_fields(
    defaults: &Map<String, Json>,
    given: &Map<String, Json>,
    within: &str,
) -> Result<(), String> {
    for (name, value) in given {
        let Some(default) = defaults.get(name) else {
            return Err(format!(
                "`{within}{name}` is no parameter here; the parameters are {}",
                listed(sorted(defaults))
            ));
        };
        if let (Json::Object(defaults), Json::Object(given)) = (default, value) {
            known_fields(defaults, given, &format!("{within}{name}."))?;
        }
    }
    Ok(())
}

fn sorted(fields: &Map<String, Json>) -> Vec<&str> {
    let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
    names.sort_unstable();
    names
}

fn lookup(value: &Json) -> Result<ColorLookup, String> {
    let path = value
        .as_str()
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| {
            format!("`{TABLE}` takes the absolute path of a .cube or .3dl file, not {value}")
        })?;
    let displayed = path.display();
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(extension.as_deref(), Some("cube" | "3dl")) {
        return Err(format!("{displayed} is no .cube or .3dl file"));
    }
    let size = std::fs::metadata(path)
        .map_err(|error| format!("{displayed} cannot be read: {error}"))?
        .len();
    if size > MAX_LOOKUP_BYTES {
        return Err(format!("{displayed} is too large for a lookup table"));
    }
    ColorLookup::read(path).map_err(|error| format!("{displayed}: {error}"))
}

fn unit(unit: Unit) -> &'static str {
    match unit {
        Unit::Plain => "",
        Unit::Pixels => " px",
        Unit::Percent => "%",
        Unit::Degrees => "°",
        Unit::Kelvin => " K",
        Unit::Seconds => " s",
        Unit::Frames => " frames",
    }
}

fn range(knob: &Knob) -> String {
    format!(
        "{}…{}{}",
        number(f64::from(*knob.scale.range.start())),
        number(f64::from(*knob.scale.range.end())),
        unit(knob.scale.unit)
    )
}

fn described(knobs: &[Knob], defaults: &Map<String, Json>, within: &str) -> Vec<String> {
    let mut groups: Vec<(Vec<&str>, String)> = Vec::new();
    let mut fields: Vec<(&String, &Json)> = defaults.iter().collect();
    fields.sort_by_key(|(name, _)| *name);
    for (name, default) in fields {
        let key = format!("{within}{name}");
        let description = match default {
            Json::Object(inner) => format!(
                "{{{}}}",
                described(knobs, inner, &format!("{key}.")).join(", ")
            ),
            Json::Number(value) => match knobs.iter().find(|knob| knob.key == key) {
                Some(knob) => format!(
                    "{} ={}",
                    range(knob),
                    number(value.as_f64().unwrap_or_default())
                ),
                None => format!("={value}"),
            },
            other => format!("={other}"),
        };
        match groups.last_mut() {
            Some((names, last)) if *last == description && default.is_object() => {
                names.push(name);
            }
            _ => groups.push((vec![name], description)),
        }
    }
    groups
        .into_iter()
        .map(|(names, description)| match within.is_empty() {
            true => format!("{} {description}", listed(names)),
            false => format!("{} {description}", names.join("|")),
        })
        .collect()
}
