use std::path::{Path, PathBuf};
use std::time::Duration;

use rikka_innertube::Innertube;
use rikka_types::{CancelToken, Locator};
use youtube_api::Video;

const EXTENSION: &str = "mp4";
const PARTIAL: &str = "part";
const LONGEST_TITLE: usize = 150;
const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Stream(#[from] youtube_stream::Error),

    #[error("live streams cannot be saved")]
    Live,

    #[error(transparent)]
    Video(rikka_video::Error),

    #[error("failed to save the video: {0}")]
    Io(#[from] std::io::Error),

    #[error("the download was cancelled")]
    Cancelled,
}

impl From<rikka_video::Error> for Error {
    fn from(error: rikka_video::Error) -> Error {
        match error {
            rikka_video::Error::Cancelled => Error::Cancelled,
            other => Error::Video(other),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub picture: Locator,
    pub sound: Locator,
    pub length: Option<Duration>,
    pub height: u32,
}

pub async fn plan(tube: &Innertube, video: &Video, ceiling: Option<u32>) -> Result<Plan, Error> {
    let streams = youtube_stream::resolve(tube, &video.id).await?;
    if streams.live {
        return Err(Error::Live);
    }
    let pick = streams
        .master
        .pick(ceiling, None)
        .ok_or_else(|| youtube_stream::Error::NoStream(video.id.to_string()))?;
    let sound = pick
        .sound
        .ok_or_else(|| youtube_stream::Error::NoStream(video.id.to_string()))?;
    Ok(Plan {
        picture: Locator::remote(pick.picture.url.clone()),
        sound: Locator::remote(sound.url.clone()),
        length: streams.length.or(video.length),
        height: pick.picture.tier(),
    })
}

pub fn save(
    plan: &Plan,
    video: &Video,
    folder: &Path,
    cancel: &CancelToken,
    mut progress: impl FnMut(f32),
) -> Result<PathBuf, Error> {
    std::fs::create_dir_all(folder)?;
    let stem = file_stem(video);
    let partial = folder.join(format!("{stem}.{PARTIAL}.{EXTENSION}"));
    let merged = rikka_video::merge(&plan.picture, &plan.sound, &partial, cancel, |reached| {
        if let Some(length) = plan.length.filter(|length| !length.is_zero()) {
            progress((reached.as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0));
        }
    });
    if let Err(error) = merged {
        if let Err(removal) = std::fs::remove_file(&partial)
            && removal.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("failed to remove {}: {removal}", partial.display());
        }
        return Err(error.into());
    }
    let destination = settle(&partial, folder, &stem)?;
    progress(1.0);
    Ok(destination)
}

fn settle(partial: &Path, folder: &Path, stem: &str) -> std::io::Result<PathBuf> {
    loop {
        let name = rikka_format::unique_name(&format!("{stem}.{EXTENSION}"), |candidate| {
            folder.join(candidate).exists()
        });
        let destination = folder.join(name);
        match rikka_fs::rename_new(partial, &destination) {
            Ok(()) => return Ok(destination),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

#[must_use]
pub fn file_stem(video: &Video) -> String {
    let title: String = video
        .title
        .chars()
        .map(
            |character| match FORBIDDEN.contains(&character) || character.is_control() {
                true => '_',
                false => character,
            },
        )
        .collect();
    let title: String = title
        .trim()
        .trim_matches('.')
        .chars()
        .take(LONGEST_TITLE)
        .collect();
    match title.is_empty() {
        true => video.id.to_string(),
        false => format!("{title} [{}]", video.id),
    }
}
