use std::path::PathBuf;

use wine_runtime::RuntimeId;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the Wine host environment is not installed")]
    HostMissing,
    #[error("{} is not installed", .0.label())]
    RuntimeMissing(RuntimeId),
    #[error("this runner needs the retired Steam runtime {0}")]
    UnsupportedRunner(String),
    #[error("this runner ships no winetricks")]
    NoWinetricks,
    #[error("failed to start the program: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("failed to use {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to record the run: {0}")]
    Record(#[from] rikka_file_format::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
