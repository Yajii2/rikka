mod base16;
mod error;
mod imported;
mod iterm;
mod jsonc;
mod vscode;

use std::path::Path;

pub use error::{Error, Result};
pub use imported::Imported;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Base16,
    VsCode,
    Iterm,
}

impl Format {
    pub const EXTENSIONS: [(Format, &'static [&'static str]); 3] = [
        (Format::Base16, &["yaml", "yml"]),
        (Format::VsCode, &["json", "jsonc"]),
        (Format::Iterm, &["itermcolors"]),
    ];

    #[must_use]
    pub fn of(path: &Path, source: &str) -> Option<Format> {
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        let by_extension = Self::EXTENSIONS.iter().find_map(|(format, extensions)| {
            extension
                .as_deref()
                .is_some_and(|extension| extensions.contains(&extension))
                .then_some(*format)
        });
        by_extension.or_else(|| {
            let start = source.trim_start();
            if start.starts_with('<') {
                Some(Format::Iterm)
            } else if start.starts_with('{') {
                Some(Format::VsCode)
            } else if start.contains("base00") {
                Some(Format::Base16)
            } else {
                None
            }
        })
    }
}

pub fn import(path: &Path, source: &str) -> Result<Imported> {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    match Format::of(path, source).ok_or(Error::UnknownFormat)? {
        Format::Base16 => base16::import(source, stem),
        Format::VsCode => vscode::import(source, stem),
        Format::Iterm => iterm::import(source, stem),
    }
}
