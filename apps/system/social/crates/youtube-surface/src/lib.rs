mod account;
mod cards;
mod comments;
mod controls;
mod desk;
mod downloads;
mod feeds;
mod keys;
mod nav;
mod pages;
mod pictures;
mod player;
mod search;
mod settings;
mod shorts;
mod sidebar;
mod surface;
mod translation;
mod tube;
mod watch;
mod wording;

use std::path::Path;

use social_surface::{Opener, Translations};
use youtube_library::Library;
use youtube_preferences::Preferences;

pub use surface::SERVICE;
pub use tube::Tube;

use crate::tube::Folders;

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();

pub fn open(state: &Path, opener: Opener, translations: Translations) -> std::io::Result<Tube> {
    let folders = Folders {
        state: state.join(SERVICE.slug),
    };
    std::fs::create_dir_all(&folders.state)?;
    let library = Library::open(&folders.state);
    Ok(Tube::new(
        opener,
        folders,
        library,
        Preferences::open(),
        translations,
    ))
}
