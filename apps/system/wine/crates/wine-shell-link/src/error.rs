#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("not a shell link")]
    Foreign,
    #[error("the shell link is truncated")]
    Truncated,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
