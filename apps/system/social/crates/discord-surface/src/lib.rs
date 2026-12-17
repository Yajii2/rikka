mod account;
mod banner;
mod brand;
mod channel_admin;
mod chat;
mod conversation;
mod desk;
mod finding;
mod friends;
mod keys;
mod manage;
mod member_menu;
mod members;
mod menus;
mod notices;
mod permission_catalog;
mod pictures;
mod profile;
mod rail;
mod screen;
mod settings;
mod sidebar;
mod signing;
mod space_admin;
mod space_sheet;
mod surface;
mod voice;
mod widgets;

use std::path::Path;
use std::sync::Arc;

use discord_client::Discord;
use discord_core::SavedAccount;
use discord_preferences::Preferences;
use discord_voice::Krisp;
use rikka_account_book::Accounts;
use social_surface::{Opener, Translations};

pub use chat::Chat;
pub use surface::SERVICE;

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();

pub fn open(
    state: &Path,
    cache: &Path,
    opener: Opener,
    translations: Translations,
) -> Result<Chat, rikka_account_book::Error> {
    let accounts = Accounts::<SavedAccount>::open(state.join(SERVICE.slug))?;
    let cache = cache.join(SERVICE.slug);
    let discord = Arc::new(Discord::open(cache.clone()));
    let krisp = Krisp::new(cache.join("krisp"));
    Ok(Chat::new(
        opener,
        discord,
        krisp,
        accounts,
        Preferences::open(),
        translations,
    ))
}
