use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub(crate) const ENTRY_POINT: &str = "_v2-entry-point";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeId {
    Sniper,
    SteamRt4,
}

impl RuntimeId {
    pub const ALL: [RuntimeId; 2] = [RuntimeId::Sniper, RuntimeId::SteamRt4];

    #[must_use]
    pub fn from_app_id(app_id: &str) -> Option<RuntimeId> {
        match app_id.trim() {
            "1628350" => Some(RuntimeId::Sniper),
            "4183110" => Some(RuntimeId::SteamRt4),
            _ => None,
        }
    }

    #[must_use]
    pub fn variant(self) -> &'static str {
        match self {
            RuntimeId::Sniper => "steamrt3",
            RuntimeId::SteamRt4 => "steamrt4",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            RuntimeId::Sniper => "Steam Linux Runtime 3 (sniper)",
            RuntimeId::SteamRt4 => "Steam Linux Runtime 4",
        }
    }

    pub(crate) fn codename(self) -> &'static str {
        match self {
            RuntimeId::Sniper => "sniper",
            RuntimeId::SteamRt4 => "steamrt4",
        }
    }

    pub(crate) fn archive(self) -> &'static str {
        match self {
            RuntimeId::Sniper => "SteamLinuxRuntime_sniper.tar.xz",
            RuntimeId::SteamRt4 => "SteamLinuxRuntime_4.tar.xz",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledRuntime {
    pub id: RuntimeId,
    pub path: PathBuf,
    pub version: Option<String>,
}

impl InstalledRuntime {
    #[must_use]
    pub fn entry_point(&self) -> PathBuf {
        self.path.join(ENTRY_POINT)
    }

    pub(crate) fn holds_entry_point(root: &Path) -> bool {
        root.join(ENTRY_POINT).is_file() && root.join("pressure-vessel").is_dir()
    }
}
