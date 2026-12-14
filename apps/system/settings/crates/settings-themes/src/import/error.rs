#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a Base16, Base24, VS Code or iTerm2 colour theme")]
    UnknownFormat,

    #[error("invalid JSON")]
    Json(#[from] serde_json::Error),

    #[error("invalid XML")]
    Xml(#[from] rikka_xml::Error),

    #[error("line {line}: {reason}")]
    Yaml { line: usize, reason: &'static str },

    #[error("the theme names no `{0}` colour")]
    Missing(String),

    #[error("`{value}` is not a colour for `{key}`")]
    InvalidColor { key: String, value: String },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
