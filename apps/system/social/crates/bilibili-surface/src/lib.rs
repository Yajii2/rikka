mod accounts;
mod actions;
mod brand;
mod cards;
mod controls;
mod danmaku;
mod desk;
mod downloads;
mod feeds;
mod hub;
mod keys;
mod nav;
mod pages;
mod pictures;
mod playback;
mod player;
mod preferences;
mod rail;
mod signing;
mod streams;
mod surface;
mod translation;
mod wording;

use std::path::Path;

use bilibili_client::Bilibili;
use social_surface::{Opener, Translations};

pub use hub::Bili;
pub use surface::SERVICE;

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();

pub fn open(
    state: &Path,
    opener: Opener,
    translations: Translations,
) -> bilibili_api::Result<Bili> {
    let service = Bilibili::open(state)?;
    Ok(Bili::new(
        service,
        preferences::Preferences::open(state),
        opener,
        translations,
    ))
}
