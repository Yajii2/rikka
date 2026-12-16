use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rikka_dirs::Paths;
use rikka_net::DiskCache;
use rikka_types::Color;
use rikka_ui::{Element, Fetch, Length, Styled, View, fetch_blocking};
use rikka_widgets::{Avatar, avatar, column_of, container, icon};
use social_kit::Service;

const KEPT_FOR: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const UNAVAILABLE: &str = "the picture cache is unavailable";
const MARK: f32 = 16.0;
const MARK_GLYPH: f32 = 10.0;
const MARK_OVERHANG: f32 = 2.0;

pub fn cache_root() -> PathBuf {
    Paths::resolve()
        .map(|paths| paths.cache_dir().join("social"))
        .unwrap_or_else(|_| std::env::temp_dir().join("rikka-social"))
}

pub fn disk_cache(name: &str) -> Option<DiskCache> {
    DiskCache::open(cache_root().join(name), KEPT_FOR)
        .inspect_err(|error| tracing::warn!("{name} cache unavailable: {error}"))
        .ok()
}

fn pictures() -> Option<&'static DiskCache> {
    static PICTURES: OnceLock<Option<DiskCache>> = OnceLock::new();
    PICTURES.get_or_init(|| disk_cache("pictures")).as_ref()
}

pub fn load(url: &str) -> Result<Arc<[u8]>, rikka_net::Error> {
    match pictures() {
        Some(cache) => cache.get_or_fetch(url),
        None => Err(rikka_net::Error::Io(std::io::Error::other(UNAVAILABLE))),
    }
}

pub fn fetching(url: &str) -> Fetch<Arc<[u8]>> {
    let url = url.to_owned();
    fetch_blocking(("social-picture", url.clone()), move || load(&url))
}

pub fn fetched(url: &str) -> Option<Arc<[u8]>> {
    fetching(url).ready().cloned()
}

pub fn face(url: Option<&str>, name: &str, side: f32) -> Avatar {
    avatar(name.to_owned())
        .extent(side)
        .picture(url.and_then(fetched).map(rikka_ui::ImageSource::from))
}

pub fn marked_face(service: &Service, url: Option<&str>, name: &str, side: f32) -> Element {
    let mark = container(
        icon(crate::mark(service))
            .extent(Length::px(MARK_GLYPH))
            .color(Color::WHITE),
    )
    .center()
    .background(crate::mark_background(service))
    .radius(MARK / 2.0)
    .size(Length::px(MARK), Length::px(MARK))
    .pinned(rikka_ui::Pin::BottomEnd, -MARK_OVERHANG, -MARK_OVERHANG);
    column_of([face(url, name, side).build(), mark.build()])
        .size(Length::px(side), Length::px(side))
        .build()
}
