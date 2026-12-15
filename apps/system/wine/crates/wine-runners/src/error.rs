#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to list {source_name} releases: {error}")]
    Releases {
        source_name: &'static str,
        #[source]
        error: rikka_net::Error,
    },
    #[error("unreadable {source_name} release list: {error}")]
    Listing {
        source_name: &'static str,
        #[source]
        error: serde_json::Error,
    },
    #[error(transparent)]
    Install(#[from] wine_install::Error),
    #[error("failed to record the runner: {0}")]
    Record(#[from] rikka_file_format::Error),
    #[error("{0} is not managed here and cannot be removed")]
    Foreign(String),
    #[error("failed to remove {name}: {source}")]
    Remove {
        name: String,
        #[source]
        source: std::io::Error,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
