use std::path::{Path, PathBuf};

use rikka_dirs::Paths;
use rikka_net::Client;
use wine_bottles::{Bottles, LauncherEntries};
use wine_install::Installer;
use wine_launch::Runs;
use wine_runners::{Releases, Runners};
use wine_runtime::{Runtimes, VALVE};

pub(crate) const USER_AGENT: &str = "rikka-wine";
const FOLDER: &str = "wine";
const COMMAND: &str = "rikka-wine";

#[derive(Debug)]
pub(crate) struct Services {
    pub(crate) bottles: Bottles,
    pub(crate) runners: Runners,
    pub(crate) runtimes: Runtimes,
    pub(crate) releases: Releases,
    pub(crate) runs: Runs,
    pub(crate) entries: LauncherEntries,
}

impl Services {
    pub(crate) fn open() -> Result<Services, String> {
        let paths = Paths::resolve().map_err(|error| error.to_string())?;
        let data = paths.data_dir().join(FOLDER);
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .map_err(|error| error.to_string())?;
        let installer = Installer::new(
            client.clone(),
            paths.cache_dir().join(FOLDER).join("downloads"),
        );
        let data_home = paths
            .data_dir()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| data.clone());
        let mut steam = vec![data_home.join("Steam/compatibilitytools.d")];
        if let Some(home) = std::env::var_os("HOME") {
            steam.push(PathBuf::from(home).join(".steam/root/compatibilitytools.d"));
        }
        let runs = paths
            .runtime_dir()
            .unwrap_or_else(|| paths.state_dir())
            .join(FOLDER)
            .join("runs");
        Ok(Services {
            bottles: Bottles::new(data.join("bottles")),
            runners: Runners::new(data.join("runners"), steam, installer.clone()),
            runtimes: Runtimes::new(data.join("runtimes"), VALVE, client.clone(), installer),
            releases: Releases::github(client),
            runs: Runs::new(runs),
            entries: LauncherEntries::new(data_home.join("applications")),
        })
    }
}

pub(crate) fn own_program() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from(COMMAND))
}

pub(crate) fn installed_program() -> PathBuf {
    rikka_open::find(COMMAND).unwrap_or_else(own_program)
}
