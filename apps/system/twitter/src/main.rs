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

use rikka_account_book::Accounts;
use rikka_app::WindowShape;
use rikka_app::prelude::*;
use rikka_dirs::Paths;
use rikka_ui_video::VideoStore;
use twitter_core::SavedAccount;

use crate::app::Twitter;

fn window(accounts: Accounts<SavedAccount>) -> Window<Twitter> {
    desk::keys(Window::new(
        move |sender| Twitter::new(sender, accounts),
        desk::view,
    ))
    .title(tr!("twitter.title"))
    .size(1280.0, 860.0)
    .min_size(640.0, 520.0)
    .on_start(|twitter: &mut Twitter| twitter.start())
    .on_shape(|twitter: &mut Twitter, shape: WindowShape| twitter.reshaped(shape))
}

rikka_app::mimalloc!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = Paths::resolve()?;
    let accounts = Accounts::<SavedAccount>::open(paths.state_dir().join("twitter"))?;
    App::new("rikka-twitter")
        .instance(Instance::single())
        .plays_video(VideoStore::default())
        .i18n(rikka_i18n::embedded!())
        .window(window(accounts))
        .run()?;
    rikka_web::wait_for_closed_runtimes();
    Ok(())
}
