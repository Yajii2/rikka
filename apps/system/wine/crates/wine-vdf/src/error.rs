#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("unexpected {found} on line {line}")]
    Unexpected { line: usize, found: String },
    #[error("unterminated string on line {line}")]
    Unterminated { line: usize },
    #[error("section opened on line {line} is never closed")]
    Unclosed { line: usize },
    #[error("key on line {line} has no value")]
    Missing { line: usize },
    #[error("sections nest deeper than {0}")]
    Depth(usize),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
