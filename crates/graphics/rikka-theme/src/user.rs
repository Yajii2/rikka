use std::fs;
use std::path::{Path, PathBuf};

use rikka_dirs::Paths;

use crate::error::{Error, Result};
use crate::registry::ThemeRegistry;
use crate::spec::ThemeSpec;

const FIRST_SUFFIX: usize = 2;

#[derive(Clone, Debug)]
pub struct UserThemes {
    dir: PathBuf,
}

impl UserThemes {
    pub const EXTENSION: &str = "toml";

    pub const PLACEHOLDER_SLUG: &str = "custom";

    pub fn open() -> Result<Self> {
        Ok(Self::at(Paths::resolve()?.user_themes()))
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    #[must_use]
    pub fn free_slug(&self, name: &str, registry: &ThemeRegistry) -> String {
        let stem = slugify(name);
        let taken = |slug: &str| registry.contains(slug) || self.file_for(slug).exists();
        if !taken(&stem) {
            return stem;
        }
        (FIRST_SUFFIX..)
            .map(|suffix| format!("{stem}-{suffix}"))
            .find(|slug| !taken(slug))
            .expect("an unbounded range of suffixes holds a free one")
    }

    pub fn save(&self, spec: &ThemeSpec, file: Option<&Path>) -> Result<PathBuf> {
        let path = match file {
            Some(file) => self.inside(file)?,
            None => self.file_for(&spec.slug),
        };
        rikka_dirs::ensure(&self.dir)?;
        rikka_fs::replace(&path, spec.to_toml()).map_err(|source| Error::WriteFile {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    pub fn remove(&self, file: &Path) -> Result<()> {
        let path = self.inside(file)?;
        fs::remove_file(&path).map_err(|source| Error::RemoveFile { path, source })
    }

    fn file_for(&self, slug: &str) -> PathBuf {
        self.dir.join(slug).with_extension(Self::EXTENSION)
    }

    fn inside(&self, file: &Path) -> Result<PathBuf> {
        let within = file.parent() == Some(self.dir.as_path())
            && file
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(Self::EXTENSION));
        match within {
            true => Ok(file.to_path_buf()),
            false => Err(Error::NotUserTheme(file.to_path_buf())),
        }
    }
}

fn slugify(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    for character in name.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    match slug.is_empty() {
        true => UserThemes::PLACEHOLDER_SLUG.to_owned(),
        false => slug.to_owned(),
    }
}
