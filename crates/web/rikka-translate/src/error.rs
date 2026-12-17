use std::fmt;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("{service} cannot translate into {language}")]
    Unsupported {
        service: &'static str,
        language: &'static str,
    },

    #[error("cannot create translation client")]
    Client(#[source] rikka_net::Error),

    #[error("cannot reach translation service")]
    Network(#[source] rikka_net::Error),

    #[error("translation request timed out")]
    Timeout,

    #[error("translation service rejected the request")]
    Refused,

    #[error("translation service rate limit exceeded")]
    RateLimited,

    #[error("translation service returned status {0}")]
    Status(u16),

    #[error("translation response exceeds {0} bytes")]
    ResponseTooLarge(usize),

    #[error("malformed translation response")]
    MalformedResponse,

    #[error("cannot obtain access key for {0}")]
    KeyUnavailable(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Failure {
    Offline,
    Busy,
    Unsupported,
    Service,
}

impl Error {
    #[must_use]
    pub fn failure(&self) -> Failure {
        match self {
            Error::Network(_) | Error::Timeout => Failure::Offline,
            Error::RateLimited => Failure::Busy,
            Error::Unsupported { .. } => Failure::Unsupported,
            Error::Client(_)
            | Error::Refused
            | Error::Status(_)
            | Error::ResponseTooLarge(_)
            | Error::MalformedResponse
            | Error::KeyUnavailable(_) => Failure::Service,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UnitError {
    #[error("unit exceeds the {0} limit")]
    TooLarge(UnitLimit),

    #[error("duplicate id {0} in unit")]
    DuplicateId(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitLimit {
    Text,
    Depth,
    Id,
}

impl fmt::Display for UnitLimit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            UnitLimit::Text => "characters per unit",
            UnitLimit::Depth => "nesting depth",
            UnitLimit::Id => "node ids",
        })
    }
}

impl From<rikka_net::Error> for Error {
    fn from(error: rikka_net::Error) -> Error {
        match error {
            rikka_net::Error::Timeout => Error::Timeout,
            rikka_net::Error::Status(status) => Error::Status(status.status().as_u16()),
            rikka_net::Error::TooLarge { limit } => Error::ResponseTooLarge(limit),
            other => Error::Network(other),
        }
    }
}
