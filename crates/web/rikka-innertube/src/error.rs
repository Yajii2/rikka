#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("YouTube is unreachable: {0}")]
    Unreachable(String),

    #[error("YouTube refused the request: {0}")]
    Refused(String),

    #[error("{0} was not found")]
    Missing(String),

    #[error("unexpected YouTube response: {0}")]
    Unreadable(String),
}

impl Error {
    pub fn unreachable(error: impl std::fmt::Display) -> Error {
        Error::Unreachable(error.to_string())
    }

    #[must_use]
    pub fn from_status(status: u16, message: String) -> Error {
        match status {
            401 | 403 => Error::Refused(message),
            404 => Error::Missing(message),
            429 | 500..600 => Error::Unreachable(message),
            _ => Error::Unreadable(message),
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
