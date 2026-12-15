use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rikka_app::prelude::*;
use rikka_dirs::Paths;
use rikka_net::DiskCache;
use youtube_api::Thumbnails;

const KEPT_FOR: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const DENSITY: f32 = 2.0;

pub(crate) fn picture(thumbnails: &Thumbnails, width: f32) -> Option<Arc<[u8]>> {
    let pixels = (width * DENSITY).round() as u32;
    let url = thumbnails.fitting(pixels)?.to_owned();
    fetch_blocking(("youtube-picture", url.clone()), move || load(&url))
        .ready()
        .cloned()
}

pub(crate) fn framed(thumbnails: &Thumbnails, width: f32, height: f32, radius: f32) -> Element {
    let face = match picture(thumbnails, width) {
        Some(bytes) => image(bytes)
            .fit(ImageFit::Cover)
            .radius(radius)
            .fill()
            .any(),
        None => Element::empty(),
    };
    container(face)
        .background(palette().surface_variant)
        .radius(radius)
        .size(Length::px(width), Length::px(height))
        .clip_content()
        .any()
}

pub(crate) fn round(thumbnails: &Thumbnails, name: &str, side: f32) -> Element {
    let picture = picture(thumbnails, side);
    avatar(name.to_owned())
        .picture(picture.map(ImageSource::from))
        .extent(side)
        .any()
}

fn load(url: &str) -> rikka_net::Result<Arc<[u8]>> {
    match disk_cache() {
        Some(cache) => cache.get_or_fetch(url),
        None => rikka_net::blocking::Client::new()
            .get_bytes(url)
            .map(|bytes| Arc::from(bytes.as_ref())),
    }
}

fn disk_cache() -> Option<&'static DiskCache> {
    static CACHE: OnceLock<Option<DiskCache>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let folder = Paths::resolve()
                .ok()?
                .cache_dir()
                .join("youtube")
                .join("pictures");
            DiskCache::open(folder, KEPT_FOR)
                .inspect_err(|error| tracing::warn!("picture cache unavailable: {error}"))
                .ok()
        })
        .as_ref()
}
