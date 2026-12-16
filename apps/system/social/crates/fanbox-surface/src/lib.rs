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
mod rail;
mod rich;
mod signing;
mod surface;

use pixiv_account::Family;
use social_surface::Opener;

pub use hub::Fanbox;
pub use surface::SERVICE;

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();

#[must_use]
pub fn open(family: Family, opener: Opener) -> Fanbox {
    Fanbox::new(family, opener)
}
