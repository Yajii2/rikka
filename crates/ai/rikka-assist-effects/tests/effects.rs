use rikka_assist_effects::{effect, find, name_of, names, retuned, settings_of, table, unknown};
use rikka_effects::Kind;
use serde_json::{Map, Value as Json, json};

fn fields(value: Json) -> Map<String, Json> {
    match value {
        Json::Object(fields) => fields,
        _ => Map::new(),
    }
}

#[test]
fn every_kind_has_a_name_the_table_lists() {
    let listed = table();
    for kind in Kind::ALL.iter().copied() {
        let name = name_of(kind);
        assert_eq!(find(name), Some(kind), "{name}");
        assert!(listed.contains(&format!("`{name}`")), "{name}");
    }
    assert_eq!(names().count(), Kind::ALL.len());
}

#[test]
fn parameters_are_checked_against_the_effect() {
    let kind = find("gaussian_blur").expect("a blur");
    let blurred = effect(kind, fields(json!({"radius": 12.0}))).expect("a radius");
    assert_eq!(settings_of(&blurred)["radius"], json!(12.0));

    let refusals = [
        (json!({"radios": 3.0}), "is no parameter here"),
        (json!({"radius": 1.0e9}), "outside"),
    ];
    for (given, reason) in refusals {
        let refused = effect(kind, fields(given)).expect_err("refused");
        assert!(refused.contains(reason), "{refused}");
    }
}

#[test]
fn retuning_keeps_what_is_not_given() {
    let kind = find("gaussian_blur").expect("a blur");
    let blurred = effect(kind, fields(json!({"radius": 12.0}))).expect("a radius");
    let defaults = settings_of(&kind.default_effect());
    let retuned = retuned(&blurred, Map::new()).expect("unchanged");
    assert_eq!(settings_of(&retuned)["radius"], json!(12.0));
    assert_eq!(settings_of(&retuned).len(), defaults.len());
}

#[test]
fn unknown_names_suggest_near_ones() {
    let suggestion = unknown("blur", &["gaussian_blur", "sharpen"]);
    assert!(suggestion.contains("perhaps gaussian_blur"), "{suggestion}");
}
