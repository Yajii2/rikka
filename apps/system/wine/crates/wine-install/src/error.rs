use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to download {name}: {source}")]
    Download {
        name: String,
        #[source]
        source: rikka_net::Error,
    },
    #[error("failed to unpack {name}: {source}")]
    Unpack {
        name: String,
        #[source]
        source: rikka_archive::Error,
    },
    #[error("{name} does not hold the expected files")]
    Layout { name: String },
    #[error("failed to place {path}: {source}")]
    Place {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("installation cancelled")]
    Cancelled,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
