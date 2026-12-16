mod opener;
pub mod pictures;
mod surface;

pub use opener::{Opener, Request};
pub use surface::{Keeping, Room, Searching, Surface};

use rikka_types::Color;
use rikka_ui::IconSource;
use social_kit::Service;

#[must_use]
pub fn mark(service: &Service) -> IconSource {
    service.mark.into()
}

#[must_use]
pub fn accent(service: &Service) -> Color {
    Color::hex(service.accent)
}

#[must_use]
pub fn mark_background(service: &Service) -> Color {
    Color::hex(service.mark_background)
}
