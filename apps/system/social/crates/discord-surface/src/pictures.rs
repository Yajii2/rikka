use std::sync::Arc;

use discord_core::Picture;
use rikka_app::prelude::*;
use rikka_net::DiskCache;

const DENSITY: f32 = 2.0;

pub(crate) fn fetched(picture: &Picture, side: f32) -> Option<Arc<[u8]>> {
    fetching(picture, side).ready().cloned()
}

pub(crate) fn fetching(picture: &Picture, side: f32) -> Fetch<Arc<[u8]>> {
    social_surface::pictures::fetching(&url_at(picture, side))
}

pub(crate) fn load(picture: &Picture, side: f32) -> Result<Arc<[u8]>, rikka_net::Error> {
    social_surface::pictures::load(&url_at(picture, side))
}

fn url_at(picture: &Picture, side: f32) -> String {
    picture.url_for_size((side * DENSITY).round() as u32)
}

pub(crate) fn disk_cache_in(name: &str) -> Option<DiskCache> {
    social_surface::pictures::disk_cache(&format!("discord-{name}"))
}

pub(crate) fn face(picture: Option<&Picture>, name: &str, side: f32) -> Avatar {
    avatar(name.to_owned()).extent(side).picture(
        picture
            .and_then(|picture| fetched(picture, side))
            .map(ImageSource::from),
    )
}
