#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a contact sheet needs at least one picture")]
    Empty,

    #[error("a {width}×{height} picture holds {expected} bytes, not {found}")]
    Size {
        width: u32,
        height: u32,
        expected: usize,
        found: usize,
    },

    #[error("failed to encode the contact sheet: {0}")]
    Encode(#[from] rikka_image::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
