use std::path::PathBuf;

const COMPOSITOR: &str = "rikka-compositor";

pub(crate) fn compositor() -> PathBuf {
    rikka_open::companion(COMPOSITOR)
}

pub(crate) fn prefix() -> Option<PathBuf> {
    let compositor = std::fs::canonicalize(compositor()).ok()?;
    Some(compositor.parent()?.parent()?.to_path_buf())
}
