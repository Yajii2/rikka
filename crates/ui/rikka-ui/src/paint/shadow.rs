use rikka_theme::Shadows;
use rikka_types::{Point, RoundedRect};

use crate::paint::ink::Ink;

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct Shadow {
    pub(crate) blur: f32,
    pub(crate) spread: f32,
    pub(crate) offset: Point,
    pub(crate) ink: Ink,
}

impl Shadow {
    pub fn new(blur: f32, ink: impl Into<Ink>) -> Self {
        Self {
            blur: blur.max(0.0),
            spread: 0.0,
            offset: Point::ZERO,
            ink: ink.into(),
        }
    }

    pub fn spread(mut self, spread: f32) -> Self {
        self.spread = spread;
        self
    }

    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = Point::new(x, y);
        self
    }

    pub(crate) fn cast(&self, shape: RoundedRect) -> RoundedRect {
        shape.spread(self.spread).translate(self.offset)
    }

    pub(crate) fn sigma(&self) -> f32 {
        self.blur * 0.5
    }
}

impl From<Shadows> for Shadow {
    fn from(shadows: Shadows) -> Self {
        let offset = shadows.offset();
        Shadow::new(shadows.softness(), shadows.ink(1.0))
            .spread(shadows.spread())
            .offset(offset.x, offset.y)
    }
}
