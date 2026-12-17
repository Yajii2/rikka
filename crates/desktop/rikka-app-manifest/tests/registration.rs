use rikka_app_manifest::{Manifest, Registration};

use crate::NOTES;

fn text(files: &[rikka_app_manifest::RegisteredFile], path: &str) -> String {
    let found = files
        .iter()
        .find(|file| file.path.to_str() == Some(path))
        .unwrap_or_else(|| panic!("{path} is registered"));
    String::from_utf8(found.contents.clone()).expect("registered files are text")
}

#[test]
fn registers_entry_service_types_and_manifest() {
    let manifest = Manifest::parse(NOTES).expect("the manifest parses");
    let command = vec![
        "/opt/notes/bin/notes".to_owned(),
        "--profile".to_owned(),
        "a b".to_owned(),
    ];
    let files = Registration::new(&manifest, &command)
        .files()
        .expect("the registration builds");

    let entry = text(&files, "applications/org.example.Notes.desktop");
    assert!(entry.contains("Name=Notes\n"));
    assert!(entry.contains("Name[ja]=ノート\n"));
    assert!(entry.contains("Exec=/opt/notes/bin/notes --profile \"a b\" %U\n"));
    assert!(entry.contains("DBusActivatable=true\n"));
    assert!(entry.contains("MimeType=text/x-example-note;x-scheme-handler/example-notes;\n"));
    assert!(entry.contains("Actions=new-note;\n"));
    assert!(entry.contains("[Desktop Action new-note]\n"));
    assert!(
        entry.contains("Exec=/opt/notes/bin/notes --profile \"a b\" --rikka-action=new-note\n")
    );

    let service = text(&files, "dbus-1/services/org.example.Notes.service");
    assert_eq!(
        service,
        "[D-BUS Service]\nName=org.example.Notes\nExec=/opt/notes/bin/notes --profile 'a b' --rikka-service\n"
    );

    let types = text(&files, "mime/packages/org.example.Notes.xml");
    assert!(types.contains("<mime-type type=\"text/x-example-note\">"));
    assert!(types.contains("<glob pattern=\"*.note\"/>"));

    assert_eq!(text(&files, "rikka/apps/org.example.Notes.toml"), NOTES);
}

#[test]
fn installs_once_and_uninstalls_everything() {
    let manifest = Manifest::parse(NOTES).expect("the manifest parses");
    let command = vec!["notes".to_owned()];
    let registration = Registration::new(&manifest, &command);
    let data = tempfile::tempdir().expect("a temporary folder");

    assert!(registration.install(data.path()).expect("installs"));
    assert!(!registration.install(data.path()).expect("installs again"));
    assert!(
        data.path()
            .join("icons/hicolor/scalable/apps/org.example.Notes.svg")
            .is_file()
    );

    registration.uninstall(data.path()).expect("uninstalls");
    for file in registration.files().expect("the registration builds") {
        assert!(!data.path().join(file.path).exists());
    }
}
