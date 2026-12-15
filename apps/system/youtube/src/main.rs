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
mod tube;
mod watch;
mod wording;

use rikka_app::WindowShape;
use rikka_app::prelude::*;
use rikka_dirs::Paths;
use youtube_library::Library;
use youtube_preferences::Preferences;

use crate::tube::{Folders, Tube};

pub(crate) const WIDTH: f32 = 1440.0;
pub(crate) const HEIGHT: f32 = 900.0;
const LEAST_WIDTH: f32 = 720.0;
const LEAST_HEIGHT: f32 = 520.0;

rikka_app::mimalloc!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = Paths::resolve()?;
    let folders = Folders {
        state: paths.state_dir().join("youtube"),
    };
    std::fs::create_dir_all(&folders.state)?;
    let library = Library::open(&folders.state);
    let preferences = Preferences::open();
    let window = keys::bind(
        Window::new(
            move |sender| Tube::new(sender, folders, library, preferences),
            desk::view,
        )
        .title(tr!("youtube.title"))
        .size(WIDTH, HEIGHT)
        .min_size(LEAST_WIDTH, LEAST_HEIGHT)
        .on_start(|tube: &mut Tube| tube.start())
        .on_open(|tube: &mut Tube, request: LaunchRequest| tube.open_request(&request))
        .on_shape(|tube: &mut Tube, shape: WindowShape| tube.shaped(shape))
        .on_close_request(|tube: &mut Tube| tube.closing())
        .title_bar(|tube: &Tube| !tube.is_fullscreen())
        .caption(desk::caption_bar),
    );
    App::new("rikka-youtube")
        .instance(Instance::single())
        .i18n(rikka_i18n::embedded!())
        .plays_video(rikka_ui_video::VideoStore::default())
        .window(window)
        .run()?;
    rikka_web::wait_for_closed_runtimes();
    rikka_video::wait_for_closed_players();
    Ok(())
}
