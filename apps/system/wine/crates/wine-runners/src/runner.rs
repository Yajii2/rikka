use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wine_runtime::RuntimeId;

use crate::source::Source;

const WAYLAND_DRIVERS: [&str; 2] = [
    "files/lib/wine/x86_64-unix/winewayland.so",
    "files/lib64/wine/x86_64-unix/winewayland.so",
];
const WINETRICKS: &str = "protonfixes/winetricks";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Managed,
    Steam,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Requirement {
    Runtime(RuntimeId),
    Host,
    Unsupported(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub wayland: bool,
    pub winetricks: bool,
}

impl Capabilities {
    pub(crate) fn probe(path: &Path) -> Capabilities {
        Capabilities {
            wayland: WAYLAND_DRIVERS
                .iter()
                .any(|driver| path.join(driver).is_file()),
            winetricks: path.join(WINETRICKS).is_file(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runner {
    pub name: String,
    pub display_name: String,
    pub path: PathBuf,
    pub origin: Origin,
    pub source: Option<Source>,
    pub published: Option<String>,
    pub commandline: String,
    pub requirement: Requirement,
    pub capabilities: Capabilities,
}

impl Runner {
    #[must_use]
    pub fn winetricks(&self) -> Option<PathBuf> {
        self.capabilities
            .winetricks
            .then(|| self.path.join(WINETRICKS))
    }

    #[must_use]
    pub fn command(&self, verb: &str) -> Vec<String> {
        let line = self.commandline.replace("%verb%", verb);
        let mut words = line.split_whitespace().map(str::to_owned);
        let mut command = Vec::new();
        if let Some(program) = words.next() {
            command.push(format!("{}{program}", self.path.display()));
        }
        command.extend(words);
        command
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub(crate) source: Source,
    pub(crate) tag: String,
    pub(crate) published: Option<String>,
}
