use crate::support::{Output, rikka};

const MANIFEST: &str = r#"
id = "org.example.Notes"
name = "Notes"
icon = "edit_note"

[[actions]]
id = "new-note"
name = "New note"
"#;

#[test]
fn install_registers_under_a_prefix_and_uninstall_removes_it() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let manifest = folder.path().join("notes.toml");
    std::fs::write(&manifest, MANIFEST).expect("the manifest is written");
    let prefix = folder.path().join("usr");
    let manifest = manifest.to_str().expect("a UTF-8 path");
    let prefix_argument = prefix.to_str().expect("a UTF-8 path");

    let missing_command = ["app", "install", manifest, "--prefix", prefix_argument];
    let refused = Output::run(&mut rikka(&missing_command)).expect_failure(&missing_command);
    assert!(refused.contains("--command"), "{refused}");

    let install = [
        "app",
        "install",
        manifest,
        "--prefix",
        prefix_argument,
        "--command",
        "/usr/bin/notes",
        "--profile",
    ];
    Output::run(&mut rikka(&install)).expect_success(&install);
    let share = prefix.join("share");
    let entry = std::fs::read_to_string(share.join("applications/org.example.Notes.desktop"))
        .expect("the desktop entry is installed");
    assert!(
        entry.contains("Exec=/usr/bin/notes --profile %U\n"),
        "{entry}"
    );
    assert!(entry.contains("Exec=/usr/bin/notes --profile --rikka-action=new-note\n"));
    assert!(
        share
            .join("dbus-1/services/org.example.Notes.service")
            .is_file()
    );
    assert!(share.join("rikka/apps/org.example.Notes.toml").is_file());

    let uninstall = ["app", "uninstall", manifest, "--prefix", prefix_argument];
    Output::run(&mut rikka(&uninstall)).expect_success(&uninstall);
    assert!(
        !share
            .join("applications/org.example.Notes.desktop")
            .exists()
    );
    assert!(!share.join("rikka/apps/org.example.Notes.toml").exists());
}
