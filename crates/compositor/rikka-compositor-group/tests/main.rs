mod arrange;
mod guide;
mod membership;
mod navigation;

use rikka_compositor_geometry::{Logical, Point, Rect, Size};

pub(crate) fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect<i32, Logical> {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

pub(crate) fn no_minimum(_: u32) -> Size<i32, Logical> {
    Size::new(0, 0)
}
