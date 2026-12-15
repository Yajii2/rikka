use rikka_seam::SeamClient;
use rikka_session::toplevels::{self, Bounds, State as Windows, Toplevel};
use rikka_types::{Point, Rect};
use rikka_ui::{State, stream};

use crate::Placement;

#[derive(Debug, Default, State)]
pub struct Toplevels {
    windows: Windows,
}

impl Toplevels {
    pub fn start(&mut self, seam: &SeamClient) {
        stream(
            toplevels::states(seam),
            |target: &mut Toplevels, windows: Windows| target.windows = windows,
        );
    }

    pub fn on<'a>(&'a self, place: &'a Placement) -> impl Iterator<Item = &'a Toplevel> {
        self.windows
            .toplevels
            .iter()
            .filter(|window| window.output == place.name)
    }

    #[must_use]
    pub fn covers(&self, place: &Placement, at: Point) -> bool {
        self.on(place)
            .filter(|window| window.on_screen && !window.minimized)
            .any(|window| local(window, place).contains(at))
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.windows.toplevels.len()
    }
}

#[must_use]
pub fn local(window: &Toplevel, place: &Placement) -> Rect {
    local_bounds(window.bounds, place)
}

#[must_use]
pub fn carried_into(part: Rect, whole: Rect, into: Rect) -> Rect {
    let (width, height) = (whole.width().max(1.0), whole.height().max(1.0));
    Rect::new(
        into.min_x() + (part.min_x() - whole.min_x()) / width * into.width(),
        into.min_y() + (part.min_y() - whole.min_y()) / height * into.height(),
        part.width() / width * into.width(),
        part.height() / height * into.height(),
    )
}

#[must_use]
pub fn local_bounds(bounds: Bounds, place: &Placement) -> Rect {
    Rect::new(
        bounds.x as f32 - place.position.x,
        bounds.y as f32 - place.position.y,
        bounds.width as f32,
        bounds.height as f32,
    )
}
