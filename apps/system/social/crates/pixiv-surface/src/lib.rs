mod accounts;
mod actions;
mod brand;
mod browse;
mod desk;
mod feeds;
mod format;
mod hub;
mod nav;
mod pages;
mod pictures;
mod preferences;
mod rail;
mod rich;
mod signing;
mod surface;
mod tiles;
mod viewer;

use std::path::Path;

use pixiv_account::Family;
use social_surface::Opener;

pub use hub::Pixiv;
pub use surface::SERVICE;

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();

#[must_use]
pub fn open(state: &Path, family: Family, opener: Opener) -> Pixiv {
    Pixiv::new(family, preferences::Preferences::open(state), opener)
}
