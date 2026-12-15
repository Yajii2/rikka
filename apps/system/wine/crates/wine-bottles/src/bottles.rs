use std::fs::File;
use std::path::{Path, PathBuf};

use rikka_file_format::JsonFormat;
use rustix::fs::{FlockOperation, flock};

use crate::bottle::Bottle;
use crate::config::{BottleConfig, Kind, Settings, slug, unique};
use crate::error::{Error, Result};

const CONFIG: &str = "bottle.json";
const LOCK: &str = "bottle.lock";
const FORMAT: JsonFormat = JsonFormat::new("rikka-wine-bottle");
const SKIPPED_ON_COPY: [&str; 4] = ["logs", LOCK, "shadercache", "prefix/shadercache"];

#[derive(Debug, Default)]
pub struct Listing {
    pub bottles: Vec<Bottle>,
    pub problems: Vec<Error>,
}

#[derive(Clone, Debug)]
pub struct Bottles {
    root: PathBuf,
}

struct Locked {
    _file: File,
}

impl Bottles {
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Bottles {
        Bottles { root: root.into() }
    }

    pub fn list(&self) -> Listing {
        let mut listing = Listing::default();
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return listing;
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let id = entry.file_name().to_string_lossy().into_owned();
            if id.starts_with('.') || !entry.path().join(CONFIG).is_file() {
                continue;
            }
            match self.get(&id) {
                Ok(bottle) => listing.bottles.push(bottle),
                Err(error) => listing.problems.push(error),
            }
        }
        sort_by_name(&mut listing.bottles);
        listing
    }

    pub fn get(&self, id: &str) -> Result<Bottle> {
        let path = self.folder(id)?;
        let config: BottleConfig =
            FORMAT
                .load(path.join(CONFIG))
                .map_err(|source| Error::Config {
                    id: id.to_owned(),
                    source,
                })?;
        Ok(Bottle {
            id: id.to_owned(),
            path,
            config,
        })
    }

    pub fn create(&self, name: &str, kind: Kind, runner: &str, now: i64) -> Result<Bottle> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        std::fs::create_dir_all(&self.root).map_err(|source| self.io(&self.root, source))?;
        let id = unique(&slug(name, "bottle"), |candidate| {
            self.root.join(candidate).exists()
        });
        let path = self.root.join(&id);
        std::fs::create_dir(&path).map_err(|source| self.io(&path, source))?;
        let config = BottleConfig {
            name: name.to_owned(),
            kind,
            runner: runner.to_owned(),
            created: now,
            game_id: None,
            settings: Settings::for_kind(kind),
            programs: Vec::new(),
            applied_overrides: Vec::new(),
        };
        FORMAT
            .save(path.join(CONFIG), &config)
            .map_err(|source| Error::Config {
                id: id.clone(),
                source,
            })?;
        Ok(Bottle { id, path, config })
    }

    pub fn update(&self, id: &str, change: impl FnOnce(&mut BottleConfig)) -> Result<Bottle> {
        let _locked = self.lock(id)?;
        let mut bottle = self.get(id)?;
        let before = bottle.config.clone();
        change(&mut bottle.config);
        if bottle.config == before {
            return Ok(bottle);
        }
        FORMAT
            .save(bottle.path.join(CONFIG), &bottle.config)
            .map_err(|source| Error::Config {
                id: id.to_owned(),
                source,
            })?;
        Ok(bottle)
    }

    pub fn remove_program(&self, id: &str, program: &str) -> Result<Bottle> {
        let bottle = self.update(id, |config| {
            config.programs.retain(|found| found.id != program)
        })?;
        let icon = bottle.icon(program);
        match std::fs::remove_file(&icon) {
            Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
                Err(self.io(&icon, source))
            }
            _ => Ok(bottle),
        }
    }

    pub fn duplicate(&self, id: &str, name: &str, now: i64) -> Result<Bottle> {
        let source = self.get(id)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let copy_id = unique(&slug(name, "bottle"), |candidate| {
            self.root.join(candidate).exists()
        });
        let staging = self.root.join(format!(".copy-{copy_id}"));
        let _ = std::fs::remove_dir_all(&staging);
        copy_tree(&source.path, &staging, Path::new("")).map_err(|error| {
            let _ = std::fs::remove_dir_all(&staging);
            self.io(&source.path, error)
        })?;
        let mut config = source.config;
        config.name = name.to_owned();
        config.created = now;
        for program in &mut config.programs {
            program.in_launcher = false;
            program.play_seconds = 0;
            program.last_played = None;
        }
        FORMAT
            .save(staging.join(CONFIG), &config)
            .map_err(|source| Error::Config {
                id: copy_id.clone(),
                source,
            })?;
        let path = self.root.join(&copy_id);
        rikka_fs::rename_new(&staging, &path).map_err(|error| self.io(&path, error))?;
        Ok(Bottle {
            id: copy_id,
            path,
            config,
        })
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let path = self.folder(id)?;
        let doomed = self.root.join(format!(".deleted-{id}"));
        std::fs::rename(&path, &doomed).map_err(|error| self.io(&path, error))?;
        std::fs::remove_dir_all(&doomed).map_err(|error| self.io(&doomed, error))
    }

    fn folder(&self, id: &str) -> Result<PathBuf> {
        if id.is_empty() || id.starts_with('.') || id.contains(['/', '\\']) {
            return Err(Error::Unknown(id.to_owned()));
        }
        let path = self.root.join(id);
        match path.join(CONFIG).is_file() {
            true => Ok(path),
            false => Err(Error::Unknown(id.to_owned())),
        }
    }

    fn lock(&self, id: &str) -> Result<Locked> {
        let path = self.folder(id)?.join(LOCK);
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|error| self.io(&path, error))?;
        flock(&file, FlockOperation::LockExclusive)
            .map_err(|error| self.io(&path, error.into()))?;
        Ok(Locked { _file: file })
    }

    fn io(&self, path: &Path, source: std::io::Error) -> Error {
        Error::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

pub fn sort_by_name(bottles: &mut [Bottle]) {
    bottles.sort_by_cached_key(|bottle| bottle.config.name.to_lowercase());
}

fn copy_tree(from: &Path, to: &Path, inside: &Path) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let relative = inside.join(&name);
        if SKIPPED_ON_COPY
            .iter()
            .any(|skipped| relative == Path::new(skipped))
        {
            continue;
        }
        let source = entry.path();
        let target = to.join(&name);
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&source)?, &target)?;
        } else if kind.is_dir() {
            copy_tree(&source, &target, &relative)?;
        } else if kind.is_file() {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}
