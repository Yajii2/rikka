use std::path::PathBuf;

use rikka_nix::{CATALOG, Location};

const PROGRAMS: &str = "/run/current-system/sw/bin";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub modules: PathBuf,
    pub flake: PathBuf,
    pub programs: PathBuf,
    pub catalog: PathBuf,
}

impl Site {
    pub fn system() -> rikka_nix::Result<Self> {
        let location = Location::system()?;
        Ok(Self {
            modules: location.modules().to_owned(),
            flake: location.flake().to_owned(),
            programs: PathBuf::from(PROGRAMS),
            catalog: PathBuf::from(CATALOG),
        })
    }
}
