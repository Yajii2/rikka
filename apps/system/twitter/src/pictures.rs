use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rikka_app::prelude::*;
use rikka_dirs::Paths;
use rikka_net::DiskCache;
use twitter_core::{PictureSize, User, sized_picture};

const KEPT_FOR: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const DENSITY: f32 = 2.0;

#[derive(Clone, Debug)]
pub(crate) struct Picture {
    source: ImageSource,
    natural: Option<(f32, f32)>,
}

fn natural(probed: Result<rikka_image::ImageInfo, rikka_image::Error>) -> Option<(f32, f32)> {
    match probed {
        Ok(info) if info.orientation.swaps_axes() => Some((info.height as f32, info.width as f32)),
        Ok(info) => Some((info.width as f32, info.height as f32)),
        Err(error) => {
            tracing::debug!("failed to read a picture's size: {error}");
            None
        }
    }
}

impl Picture {
    pub(crate) fn from_bytes(bytes: Arc<[u8]>) -> Picture {
        Picture {
            natural: natural(rikka_image::read(&bytes[..]).probe()),
            source: ImageSource::from(bytes),
        }
    }

    fn from_file(path: &Path) -> Picture {
        Picture {
            natural: natural(rikka_image::read(path).probe()),
            source: ImageSource::file(path),
        }
    }

    pub(crate) fn source(&self) -> ImageSource {
        self.source.clone()
    }

    pub(crate) fn image(&self) -> Image {
        let shown = image(self.source());
        match self.natural {
            Some((width, height)) => shown.natural_size(width, height),
            None => shown,
        }
    }
}

pub(crate) fn fetched(url: &str) -> Option<Picture> {
    fetching(url).ready().cloned()
}

pub(crate) fn fetching(url: &str) -> Fetch<Picture> {
    let url = url.to_owned();
    fetch_blocking(("twitter-picture", url.clone()), move || {
        bytes_of(&url).map(Picture::from_bytes)
    })
}

pub(crate) fn local(path: &Path) -> Option<Picture> {
    let path = path.to_owned();
    fetch_blocking(("twitter-local-picture", path.clone()), move || {
        Ok::<_, std::convert::Infallible>(Picture::from_file(&path))
    })
    .ready()
    .cloned()
}

pub(crate) fn media_url(url: &str, shown: f32) -> String {
    sized_picture(url, PictureSize::for_pixels((shown * DENSITY) as u32))
}

fn bytes_of(url: &str) -> Result<Arc<[u8]>, rikka_net::Error> {
    match disk_cache() {
        Some(cache) => cache.get_or_fetch(url),
        None => Err(rikka_net::Error::Io(std::io::Error::other(
            "the picture cache is unavailable",
        ))),
    }
}

pub(crate) fn cache_root() -> PathBuf {
    Paths::resolve()
        .map(|paths| paths.cache_dir().join("twitter"))
        .unwrap_or_else(|_| std::env::temp_dir().join("rikka-twitter"))
}

pub(crate) fn disk_cache_in(name: &str) -> Option<DiskCache> {
    DiskCache::open(cache_root().join(name), KEPT_FOR)
        .inspect_err(|error| tracing::warn!("{name} cache unavailable: {error}"))
        .ok()
}

fn disk_cache() -> Option<&'static DiskCache> {
    static DISK_CACHE: OnceLock<Option<DiskCache>> = OnceLock::new();
    DISK_CACHE
        .get_or_init(|| disk_cache_in("pictures"))
        .as_ref()
}

pub(crate) fn face(user: &User, side: f32) -> Avatar {
    let picture = user
        .avatar
        .as_ref()
        .and_then(|avatar| fetched(&avatar.url_for((side * DENSITY) as u32)))
        .map(|picture| picture.source());
    let face = avatar(user.name.clone()).extent(side).picture(picture);
    if user.square {
        face.radius(side * 0.18)
    } else {
        face
    }
}

pub(crate) fn picture(url: &str, shown: f32) -> Option<Picture> {
    fetched(&media_url(url, shown))
}
