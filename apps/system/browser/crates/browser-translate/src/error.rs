use std::fmt;

use rikka_translate::UnitError;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("malformed page message: {0} is missing or has the wrong type")]
    Malformed(&'static str),

    #[error("unknown page message kind \"{0}\"")]
    UnknownKind(String),

    #[error("page message exceeds the {0} limit")]
    TooLarge(Limit),

    #[error("invalid unit in page message")]
    Unit(#[from] UnitError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Units,
    Sample,
    Language,
}

impl fmt::Display for Limit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Limit::Units => "units per message",
            Limit::Sample => "sample length",
            Limit::Language => "language tag length",
        })
    }
}
