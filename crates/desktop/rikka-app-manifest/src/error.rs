use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read the manifest: {0}")]
    Syntax(#[from] toml::de::Error),

    #[error("invalid manifest field `{field}`: {reason}")]
    Invalid { field: String, reason: String },

    #[error("invalid manifest settings: {0}")]
    Settings(#[from] rikka_settings::Error),

    #[error("failed to draw the icon: {0}")]
    Icon(String),

    #[error("failed to write `{path}`: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[cfg(windows)]
    #[error("failed to register with Windows: {0}")]
    Registry(#[from] windows::core::Error),
}

impl Error {
    pub(crate) fn invalid(field: impl Into<String>, reason: impl Into<String>) -> Error {
        Error::Invalid {
            field: field.into(),
            reason: reason.into(),
        }
    }
}
