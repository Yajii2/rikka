mod base16;
mod draft;
mod iterm;
mod vscode;

use std::path::Path;

use rikka_theme::ThemeSpec;
use settings_themes::import::{Error, Imported, import};

pub(crate) fn imported(file: &str, source: &str) -> Imported {
    import(Path::new(file), source).unwrap_or_else(|error| panic!("{file} imports: {error}"))
}

pub(crate) fn wearable(theme: Imported) -> ThemeSpec {
    let spec = theme.spec("imported").expect("valid slug");
    let read = ThemeSpec::from_toml_str(&spec.to_toml()).expect("imported theme reads back");
    assert_eq!(read, spec);
    spec
}

#[test]
fn refuses_what_is_no_theme() {
    assert!(matches!(
        import(Path::new("notes.txt"), "hello"),
        Err(Error::UnknownFormat)
    ));
    assert!(matches!(
        import(Path::new("theme.json"), "{ \"colors\": {} }"),
        Err(Error::Missing(_))
    ));
    assert!(matches!(
        import(Path::new("theme.json"), "{ \"colors\": "),
        Err(Error::Json(_))
    ));
}
