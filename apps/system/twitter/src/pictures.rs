use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rikka_app::prelude::*;
use rikka_dirs::Paths;
use rikka_net::DiskCache;
use twitter_core::{PictureSize, User, sized_picture};

const KEPT_FOR: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const DENSITY: f32 = 2.0;

pub(crate) fn fetched(url: &str) -> Option<Arc<[u8]>> {
    fetching(url).ready().cloned()
}

pub(crate) fn fetching(url: &str) -> Fetch<Arc<[u8]>> {
    let url = url.to_owned();
    fetch_blocking(("twitter-picture", url.clone()), move || bytes_of(&url))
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
        .map(ImageSource::from);
    let face = avatar(user.name.clone()).extent(side).picture(picture);
    if user.square {
        face.radius(side * 0.18)
    } else {
        face
    }
}

pub(crate) fn picture(url: &str, shown: f32) -> Option<ImageSource> {
    fetched(&media_url(url, shown)).map(ImageSource::from)
}
