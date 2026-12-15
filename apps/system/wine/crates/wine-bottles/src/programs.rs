use std::path::{Path, PathBuf};

use rikka_image::{Image, Png};
use wine_pe::{Executable, IconChoice};
use wine_shell_link::ShellLink;

use crate::bottle::Bottle;
use crate::config::{BottleConfig, Program, ProgramOrigin};
use crate::error::{Error, Result};

const MENU_FOLDERS: [&str; 4] = [
    "ProgramData/Microsoft/Windows/Start Menu/Programs",
    "users/steamuser/AppData/Roaming/Microsoft/Windows/Start Menu/Programs",
    "users/Public/Desktop",
    "users/steamuser/Desktop",
];
const DEEPEST: usize = 6;
const LARGEST_EXECUTABLE: u64 = 512 << 20;
const ICON_SIZE: u32 = 256;
const SKIPPED: [&str; 6] = [
    "unins",
    "uninstall",
    "deinstall",
    "remove",
    "readme",
    "helper",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discovered {
    pub name: String,
    pub executable: String,
    pub arguments: String,
    pub working_dir: Option<String>,
    pub icon: (PathBuf, IconChoice),
}

impl Bottle {
    #[must_use]
    pub fn discover(&self) -> Vec<Discovered> {
        let drive_c = self.drive_c();
        let mut links = Vec::new();
        for folder in MENU_FOLDERS {
            collect_links(&drive_c.join(folder), 0, &mut links);
        }
        let mut found: Vec<Discovered> = Vec::new();
        for link in links {
            let Some(discovered) = self.read_link(&link) else {
                continue;
            };
            if !found.iter().any(|known| {
                known
                    .executable
                    .eq_ignore_ascii_case(&discovered.executable)
            }) {
                found.push(discovered);
            }
        }
        found
    }

    fn read_link(&self, link: &Path) -> Option<Discovered> {
        let bytes = std::fs::read(link).ok()?;
        let parsed = ShellLink::parse(&bytes).ok()?;
        let name = link.file_stem()?.to_string_lossy().into_owned();
        let lowered = name.to_lowercase();
        if SKIPPED.iter().any(|skipped| lowered.contains(skipped)) {
            return None;
        }
        let target = parsed.target.as_deref().map(str::to_owned).or_else(|| {
            let relative = parsed.relative_path.as_deref()?;
            let joined = link.parent()?.join(relative.replace('\\', "/"));
            Some(self.windows_path(&joined))
        })?;
        let unix = self.unix_path(&target)?;
        let is_executable = unix
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
        if !is_executable || !unix.is_file() {
            return None;
        }
        let executable_name = unix.file_name()?.to_string_lossy().to_lowercase();
        if SKIPPED
            .iter()
            .any(|skipped| executable_name.contains(skipped))
        {
            return None;
        }
        let icon = parsed
            .icon
            .as_ref()
            .and_then(|location| {
                let path = self.unix_path(&location.path)?;
                path.is_file()
                    .then(|| (path, IconChoice::from_location(location.index)))
            })
            .unwrap_or_else(|| (unix.clone(), IconChoice::Index(0)));
        Some(Discovered {
            name,
            executable: self.windows_path(&unix),
            arguments: parsed.arguments.unwrap_or_default(),
            working_dir: parsed.working_dir,
            icon,
        })
    }

    pub fn save_icon(&self, program: &str, source: &Path, choice: IconChoice) -> Result<()> {
        let failed = |source| Error::Icon {
            program: program.to_owned(),
            source,
        };
        let bytes = match source.extension() {
            Some(extension) if extension.eq_ignore_ascii_case("ico") => std::fs::read(source).ok(),
            _ => executable_icon(source, choice),
        };
        let Some(bytes) = bytes else {
            return Ok(());
        };
        let image = Image::from_bytes(&bytes)
            .and_then(|image| image.thumbnail(ICON_SIZE, ICON_SIZE))
            .map_err(failed)?;
        let folder = self.icons();
        std::fs::create_dir_all(&folder).map_err(|source| Error::Io {
            path: folder.clone(),
            source,
        })?;
        image.write(Png).to(self.icon(program)).map_err(failed)
    }
}

impl BottleConfig {
    pub fn merge_discovered(&mut self, discovered: &[Discovered]) -> Vec<String> {
        let mut added = Vec::new();
        for found in discovered {
            if self
                .programs
                .iter()
                .any(|known| known.executable.eq_ignore_ascii_case(&found.executable))
            {
                continue;
            }
            let id = self.unique_program_id(&found.name);
            self.programs.push(Program {
                id: id.clone(),
                name: found.name.clone(),
                executable: found.executable.clone(),
                arguments: found.arguments.clone(),
                working_dir: found.working_dir.clone(),
                origin: ProgramOrigin::StartMenu,
                hidden: false,
                in_launcher: false,
                play_seconds: 0,
                last_played: None,
            });
            added.push(id);
        }
        added
    }

    pub fn add_program(&mut self, name: &str, executable: String, arguments: String) -> String {
        let id = self.unique_program_id(name);
        self.programs.push(Program {
            id: id.clone(),
            name: name.to_owned(),
            executable,
            arguments,
            working_dir: None,
            origin: ProgramOrigin::Added,
            hidden: false,
            in_launcher: false,
            play_seconds: 0,
            last_played: None,
        });
        id
    }
}

#[must_use]
pub fn program_name(executable: &Path) -> String {
    let fallback = || {
        executable
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let Ok(bytes) = read_bounded(executable) else {
        return fallback();
    };
    Executable::parse(&bytes)
        .ok()
        .and_then(|parsed| parsed.version_strings().ok().flatten())
        .and_then(|strings| strings.product_name.or(strings.file_description))
        .unwrap_or_else(fallback)
}

fn executable_icon(path: &Path, choice: IconChoice) -> Option<Vec<u8>> {
    let bytes = read_bounded(path).ok()?;
    let parsed = Executable::parse(&bytes).ok()?;
    parsed.icon(choice).ok().flatten()
}

fn read_bounded(path: &Path) -> std::io::Result<Vec<u8>> {
    let size = std::fs::metadata(path)?.len();
    if size > LARGEST_EXECUTABLE {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    std::fs::read(path)
}

fn collect_links(folder: &Path, depth: usize, links: &mut Vec<PathBuf>) {
    if depth > DEEPEST {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(std::result::Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_links(&path, depth + 1, links);
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
        {
            links.push(path);
        }
    }
}
