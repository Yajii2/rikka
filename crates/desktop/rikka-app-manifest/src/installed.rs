use std::path::{Path, PathBuf};

use crate::manifest::{Manifest, check_id};
use crate::registration::MANIFESTS;

/// The manifests of the registered applications, each id once: the person's registration
/// before the system's. Unreadable manifests are skipped and logged.
#[must_use]
pub fn installed() -> Vec<Manifest> {
    let mut found: Vec<Manifest> = Vec::new();
    for folder in manifest_folders() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "toml")
            })
            .collect();
        paths.sort();
        for path in paths {
            if let Some(manifest) = read(&path)
                && !found.iter().any(|known| known.id() == manifest.id())
            {
                found.push(manifest);
            }
        }
    }
    found
}

/// The registered manifest of one application, the person's registration before the system's.
/// An id that is not a valid application id finds nothing, so it never names another path.
#[must_use]
pub fn installed_manifest(id: &str) -> Option<Manifest> {
    check_id(id).ok()?;
    let file = format!("{id}.toml");
    manifest_folders()
        .into_iter()
        .map(|folder| folder.join(&file))
        .filter(|path| path.is_file())
        .find_map(|path| read(&path))
        .filter(|manifest| manifest.id() == id)
}

fn manifest_folders() -> Vec<PathBuf> {
    rikka_dirs::data_home()
        .into_iter()
        .chain(rikka_dirs::data_dirs())
        .map(|dir| dir.join(MANIFESTS))
        .collect()
}

fn read(path: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(path)
        .inspect_err(|error| tracing::warn!("failed to read {}: {error}", path.display()))
        .ok()?;
    Manifest::parse(&text)
        .inspect_err(|error| tracing::warn!("skipping {}: {error}", path.display()))
        .ok()
}
