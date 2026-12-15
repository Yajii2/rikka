use std::path::Path;

use rikka_xdg::{DesktopEntry, DesktopFile, Exec};

fn reparsed(file: &DesktopFile) -> DesktopEntry {
    DesktopEntry::parse(
        "written.desktop",
        Path::new("/x/written.desktop"),
        &file.to_string(),
        &[],
    )
    .expect("a written entry parses")
}

#[test]
fn written_entry_round_trips_through_the_parser() {
    let argv = [
        "/opt/rikka/bin/rikka-wine",
        "run",
        "My Bottle",
        "--program",
        r#"C:\Games\"Quoted" $HOME `tick`"#,
        "100%",
        "",
    ];
    let file = DesktopFile::new(" Spaced Name ", &argv)
        .comment("line one\nline two")
        .icon("/home/me/icons/game.png")
        .categories(&["Game", "Semi;colon"])
        .keywords(&["wine", "proton"])
        .startup_wm_class("game.exe");
    let entry = reparsed(&file);

    assert_eq!(entry.name, " Spaced Name ");
    assert_eq!(Exec::words(&entry.exec), argv);
    assert_eq!(entry.comment.as_deref(), Some("line one\nline two"));
    assert_eq!(entry.icon.as_deref(), Some("/home/me/icons/game.png"));
    assert_eq!(entry.categories, ["Game", "Semi;colon"]);
    assert_eq!(entry.keywords, ["wine", "proton"]);
    assert_eq!(entry.startup_wm_class.as_deref(), Some("game.exe"));
}

#[test]
fn later_field_replaces_earlier_one() {
    let file = DesktopFile::new("App", &["app"])
        .icon("first")
        .icon("second");
    assert_eq!(reparsed(&file).icon.as_deref(), Some("second"));
    assert_eq!(file.to_string().matches("Icon=").count(), 1);
}
