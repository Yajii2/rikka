#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("not a Windows executable")]
    NotExecutable,
    #[error("the executable is truncated")]
    Truncated,
    #[error("unknown optional header kind {0:#x}")]
    OptionalHeader(u16),
    #[error("resource address {0:#x} lies outside every section")]
    Address(u32),
    #[error("resource of {0} bytes is too large")]
    TooLarge(u32),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
