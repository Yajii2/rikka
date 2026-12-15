use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no bottle named {0}")]
    Unknown(String),
    #[error("a bottle needs a name")]
    EmptyName,
    #[error("bottle {id} has an unreadable configuration: {source}")]
    Config {
        id: String,
        #[source]
        source: rikka_file_format::Error,
    },
    #[error("failed to use {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("unreadable registry {path}: {source}")]
    Registry {
        path: PathBuf,
        #[source]
        source: wine_registry::Error,
    },
    #[error("failed to save the icon of {program}: {source}")]
    Icon {
        program: String,
        #[source]
        source: rikka_image::Error,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
