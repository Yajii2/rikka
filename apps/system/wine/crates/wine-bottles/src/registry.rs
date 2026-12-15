use std::time::SystemTime;

use wine_registry::{Data, Hive};

use crate::bottle::Bottle;
use crate::error::{Error, Result};

const WINE: &str = "Software\\Wine";
const OVERRIDES: &str = "Software\\Wine\\DllOverrides";
const VERSION: &str = "Version";
const USER_HIVE: &str = "user.reg";

impl Bottle {
    pub fn sync_registry(&self, now: SystemTime) -> Result<Option<Vec<String>>> {
        let path = self.prefix().join(USER_HIVE);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(Error::Io { path, source }),
        };
        let mut hive = Hive::parse(&text).map_err(|source| Error::Registry {
            path: path.clone(),
            source,
        })?;
        let settings = &self.config.settings;
        let set = |hive: &mut Hive, key: &str, name: &str, value: &str| {
            hive.set(key, Some(name), Data::String(value.to_owned()), now)
                .map_err(|source| Error::Registry {
                    path: path.clone(),
                    source,
                })
        };
        set(
            &mut hive,
            WINE,
            VERSION,
            settings.windows_version.wine_name(),
        )?;
        let mut applied = Vec::new();
        for item in &settings.dll_overrides {
            let name = item.name.trim().to_ascii_lowercase();
            if name.is_empty() {
                continue;
            }
            set(&mut hive, OVERRIDES, &name, item.mode.wine_value())?;
            applied.push(name);
        }
        for stale in &self.config.applied_overrides {
            if !applied.contains(stale) {
                hive.remove(OVERRIDES, Some(stale));
            }
        }
        let written = hive.to_string();
        if written != text {
            rikka_fs::replace(&path, written.as_bytes())
                .map_err(|source| Error::Io { path, source })?;
        }
        Ok(Some(applied))
    }
}
