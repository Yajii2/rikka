mod app;
mod brand;
mod chats;
mod composer;
mod desk;
mod feeds;
mod format;
mod gallery;
mod navigation;
mod pages;
mod pictures;
mod posts;
mod rail;
mod sidebar;
mod signing;

use std::path::Path;

use rikka_account_book::Accounts;
use social_surface::{Opener, Translations};
use twitter_core::SavedAccount;

pub use app::Twitter;
pub use app::surface::SERVICE;

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();

pub fn open(
    state: &Path,
    opener: Opener,
    translations: Translations,
) -> Result<Twitter, rikka_account_book::Error> {
    let accounts = Accounts::<SavedAccount>::open(state.join("twitter"))?;
    Ok(Twitter::new(accounts, opener, translations))
}
