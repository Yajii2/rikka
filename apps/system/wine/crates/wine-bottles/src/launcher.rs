use std::path::{Path, PathBuf};

use rikka_xdg::DesktopFile;

use crate::bottle::Bottle;
use crate::config::Program;
use crate::error::{Error, Result};

const PREFIX: &str = "rikka-wine-";

#[derive(Clone, Debug)]
pub struct LauncherEntries {
    applications: PathBuf,
}

impl LauncherEntries {
    #[must_use]
    pub fn new(applications: impl Into<PathBuf>) -> LauncherEntries {
        LauncherEntries {
            applications: applications.into(),
        }
    }

    #[must_use]
    pub fn path(&self, bottle: &str, program: &str) -> PathBuf {
        self.applications
            .join(format!("{PREFIX}{bottle}--{program}.desktop"))
    }

    pub fn write(
        &self,
        bottle: &Bottle,
        program: &Program,
        command: &[String],
        category: &str,
    ) -> Result<()> {
        let mut file = DesktopFile::new(&program.name, command)
            .comment(&bottle.config.name)
            .categories(&[category])
            .keywords(&["wine", "proton", bottle.config.name.as_str()])
            .startup_notify(false);
        let icon = bottle.icon(&program.id);
        if icon.is_file() {
            file = file.icon(icon.to_string_lossy());
        }
        if let Some(class) = bottle.unix_path(&program.executable).and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        }) {
            file = file.startup_wm_class(class);
        }
        let path = self.path(&bottle.id, &program.id);
        let text = file.to_string();
        if std::fs::read_to_string(&path).is_ok_and(|written| written == text) {
            return Ok(());
        }
        std::fs::create_dir_all(&self.applications).map_err(|source| Error::Io {
            path: self.applications.clone(),
            source,
        })?;
        rikka_fs::replace(&path, text).map_err(|source| Error::Io { path, source })
    }

    pub fn remove(&self, bottle: &str, program: &str) -> Result<()> {
        remove_file(&self.path(bottle, program))
    }

    pub fn remove_bottle(&self, bottle: &str) -> Result<()> {
        let prefix = format!("{PREFIX}{bottle}--");
        let Ok(entries) = std::fs::read_dir(&self.applications) else {
            return Ok(());
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                remove_file(&entry.path())?;
            }
        }
        Ok(())
    }
}

fn remove_file(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(Error::Io {
            path: path.to_path_buf(),
            source,
        }),
        _ => Ok(()),
    }
}
