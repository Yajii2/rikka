#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("not a Wine registry file")]
    Foreign,
    #[error("malformed key header on line {0}")]
    Key(usize),
    #[error("malformed value on line {0}")]
    Value(usize),
    #[error("value on line {0} comes before any key")]
    Orphan(usize),
    #[error("a key path cannot be empty")]
    EmptyPath,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
