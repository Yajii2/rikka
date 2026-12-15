#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to ask for the newest Steam Linux Runtime: {0}")]
    Lookup(#[source] rikka_net::Error),
    #[error("the runtime image list names no {0}")]
    Unlisted(String),
    #[error(transparent)]
    Install(#[from] wine_install::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
