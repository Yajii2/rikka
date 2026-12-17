use rikka_app_manifest::{Error, LANGUAGE_KEY, LaunchFlag, Manifest};
use rikka_settings::{Value, ValueType};

use crate::NOTES;

#[test]
fn reads_identity_settings_and_entry_points() {
    let manifest = Manifest::parse(NOTES).expect("the manifest parses");

    assert_eq!(manifest.id(), "org.example.Notes");
    assert_eq!(manifest.name().default_text(), "Notes");
    assert_eq!(manifest.name().for_language("ja-JP"), "ノート");
    assert_eq!(manifest.name().for_language("fr"), "Notes");
    assert_eq!(manifest.icon().symbol(), "edit_note");
    assert_eq!(manifest.icon().color(), [0x33, 0x66, 0xff]);
    assert_eq!(manifest.command(), Some(&["notes".to_owned()][..]));

    let settings = manifest.settings();
    assert_eq!(settings.domain(), "org.example.notes");
    let size = settings
        .require("font_size")
        .expect("font_size is declared");
    assert_eq!(size.value_type(), ValueType::Int);
    assert!(size.accepts(Value::Int(100)).is_err());
    let theme = settings.require("theme").expect("theme is declared");
    assert!(theme.accepts(Value::String("sepia".to_owned())).is_err());
    assert!(settings.key_named(LANGUAGE_KEY).is_some());
    assert_eq!(
        manifest
            .setting_summary("font_size")
            .map(|summary| summary.for_language("ja")),
        Some("文字の大きさ")
    );

    assert_eq!(manifest.actions()[0].id(), "new-note");
    assert_eq!(manifest.file_types()[0].extensions(), ["note"]);
    assert_eq!(manifest.uri_schemes(), ["example-notes"]);
}

#[test]
fn refuses_what_the_desktop_could_not_register() {
    let refused = [
        ("id = \"notes\"\nname = \"Notes\"", "id"),
        ("id = \"org.example.Notes\"\nname = \"\"", "name"),
        ("id = \"org.example.Notes\"\nname = { ja = \"ノート\" }", ""),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\nicon = \"no_such_symbol\"",
            "icon",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\ncolor = \"blue\"",
            "color",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\n[[settings]]\nkey = \"language\"\ndefault = \"\"",
            "settings.language",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\n[[settings]]\nkey = \"size\"\ndefault = 1\nminimum = 0",
            "settings.size",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\nuri_schemes = [\"Notes\"]",
            "uri_schemes[0]",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\n[[file_types]]\nmime_type = \"note\"",
            "file_types[0].mime_type",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\n[[actions]]\nid = \"a\"\nname = \"A\"\n[[actions]]\nid = \"a\"\nname = \"B\"",
            "actions[1]",
        ),
        (
            "id = \"org.example.Notes\"\nname = \"Notes\"\nunknown = 1",
            "",
        ),
    ];
    for (text, field) in refused {
        match Manifest::parse(text) {
            Err(Error::Invalid { field: named, .. }) => assert_eq!(named, field, "{text}"),
            Err(Error::Syntax(_)) => assert!(field.is_empty(), "{text}"),
            other => panic!("{text} gave {other:?}"),
        }
    }
}

#[test]
fn draws_its_icon_as_a_tile() {
    let manifest = Manifest::parse(NOTES).expect("the manifest parses");
    let svg = manifest.icon().svg().expect("the icon draws");
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("fill=\"#3366ff\""));
    assert!(svg.contains("<path fill=\"#ffffff\" d=\"M"));
    let png = manifest.icon().png(64).expect("the icon rasterizes");
    assert_eq!(&png[1..4], b"PNG");
}

#[test]
fn launch_flags_round_trip() {
    for flag in [
        LaunchFlag::Service,
        LaunchFlag::Startup,
        LaunchFlag::Action("new-note"),
    ] {
        assert_eq!(LaunchFlag::parse(&flag.to_argument()), Some(flag));
    }
    for other in [
        "--rikka-action=",
        "--rikka-actions",
        "notes.txt",
        "--profile",
    ] {
        assert_eq!(LaunchFlag::parse(other), None, "{other}");
    }
}
