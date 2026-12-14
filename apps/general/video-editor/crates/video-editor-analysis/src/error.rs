use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {}: {error}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        error: std::io::Error,
    },

    #[error("failed to decode the sound: {0}")]
    Sound(#[from] rikka_audio_decode::Error),

    #[error("failed to decode the picture: {0}")]
    Picture(#[from] rikka_video::Error),

    #[error(transparent)]
    Measure(#[from] rikka_audio_analysis::Error),

    #[error("the cached analysis is unreadable: {0}")]
    Cache(#[from] rikka_file_format::DecodeError),

    #[error("the cached analysis belongs to another file")]
    Stale,

    #[error("analysis stopped")]
    Stopped,

    #[error("failed to start the analysis thread: {0}")]
    Spawn(rikka_worker::Error<std::convert::Infallible>),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
